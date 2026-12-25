//! What packages of every kind share: a ZIP whose manifest names each other file with its
//! checksum, opened again as strictly as it was made.

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};

use cad3d_model::names::{file_stem, one_line};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::build::{LENGTH_TOLERANCE, VOLUME_TOLERANCE};
use crate::spec::sha256_hex;

pub const MANIFEST: &str = "manifest.json";
/// The most a file of a package may unpack to.
const MAX_FILE: u64 = 64 * 1024 * 1024;

/// A file on its way into a package: its name, what a STEP file holds, and its bytes.
pub type Packed = (String, Option<String>, Vec<u8>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileEntry {
    pub path: String,
    /// What a STEP file holds: an element's name, or `assembly`.
    pub holds: Option<String>,
    pub bytes: u64,
    pub sha256: String,
}

pub fn pretty(v: &impl Serialize) -> Vec<u8> {
    let mut out = serde_json::to_vec_pretty(v).expect("it is JSON");
    out.push(b'\n');
    out
}

/// The name of the STEP file of `holds` in the package called `stem`.
pub fn step_name(stem: &str, holds: &str) -> String {
    format!("{stem}_{holds}.step")
}

/// What the files of `revision` of `project` are called after.
pub fn stem(project: &str, revision: &str) -> String {
    format!("{}_{revision}", file_stem(project))
}

/// `files` as a manifest names them.
pub fn listed(files: &[Packed]) -> Vec<FileEntry> {
    let one = |(path, holds, bytes): &Packed| FileEntry {
        path: path.clone(),
        holds: holds.clone(),
        bytes: bytes.len() as u64,
        sha256: sha256_hex(bytes),
    };
    files.iter().map(one).collect()
}

/// `files` and the manifest in one ZIP.
pub fn zipped(files: &[Packed], manifest: &impl Serialize) -> Result<Vec<u8>, Vec<String>> {
    let all = || -> zip::result::ZipResult<Vec<u8>> {
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let last = (MANIFEST.to_string(), None, pretty(manifest));
        for (name, _, bytes) in files.iter().chain([&last]) {
            z.start_file(name.as_str(), options)?;
            z.write_all(bytes)?;
        }
        Ok(z.finish()?.into_inner())
    };
    all().map_err(|e| vec![format!("Không ghi được ZIP: {e}.")])
}

/// The kind of package `bytes` say they are.
pub fn format(bytes: &[u8]) -> Option<String> {
    let mut z = ZipArchive::new(Cursor::new(bytes)).ok()?;
    let f = z.by_name(MANIFEST).ok()?;
    let m: Value = serde_json::from_reader(f.take(MAX_FILE)).ok()?;
    m["format"].as_str().map(String::from)
}

/// The files of a ZIP that every program unpacks alike: each once, by a plain name, and the same
/// whether the archive is read from its list or from its start.
pub fn unpacked(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Vec<String>> {
    let one = |m: String| vec![m];
    let broken = |e: zip::result::ZipError| one(format!("ZIP hỏng: {e}."));
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    if z.has_duplicate_names() {
        let twice = twice(bytes, z.central_directory_start());
        let name = twice.map_or(String::new(), |name| format!(" {}", one_line(&name)));
        return Err(one(format!("Gói có hai mục trùng tên{name}.")));
    }
    z.validate_header_consistency().map_err(broken)?;
    let mut files = Vec::new();
    for k in 0..z.len() {
        let mut f = z.by_index(k).map_err(broken)?;
        let name = f.name().map_err(broken)?.into_owned();
        if name.contains(['/', '\\', ':']) {
            return Err(one(format!("{name:?} không phải tên tệp trơn.")));
        }
        let mut data = Vec::new();
        let read = f.by_ref().take(MAX_FILE + 1).read_to_end(&mut data);
        read.map_err(|e| one(format!("Không giải nén được {name}: {e}.")))?;
        if data.len() as u64 > MAX_FILE {
            return Err(one(format!("{name} quá lớn.")));
        }
        files.push((name, data));
    }
    Ok(files)
}

/// The first name that the list of a ZIP, which starts at `from`, has twice. The reader says only
/// that there is one. Laid out as in the ZIP file format specification, 4.3.12.
fn twice(bytes: &[u8], from: u64) -> Option<String> {
    let mut rest = bytes.get(usize::try_from(from).ok()?..)?;
    let mut seen = BTreeSet::new();
    while rest.starts_with(b"PK\x01\x02") {
        let long =
            |at: usize| Some(usize::from(*rest.get(at)?) | usize::from(*rest.get(at + 1)?) << 8);
        let (name, extra, remark) = (long(28)?, long(30)?, long(32)?);
        let is = rest.get(46..46 + name)?;
        if !seen.insert(is) {
            return Some(String::from_utf8_lossy(is).into_owned());
        }
        rest = rest.get(46 + name + extra + remark..)?;
    }
    None
}

/// The files of an opened package.
pub struct Unpacked(Vec<(String, Vec<u8>)>);

impl Unpacked {
    pub fn new(bytes: &[u8]) -> Result<Unpacked, Vec<String>> {
        unpacked(bytes).map(Unpacked)
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        let mut all = self.0.iter();
        all.find(|f| f.0 == name).map(|f| f.1.as_slice())
    }

    /// The JSON file `name` read as a `T`.
    pub fn json<T: for<'a> Deserialize<'a>>(&self, name: &str) -> Result<T, Vec<String>> {
        let bytes = self
            .get(name)
            .ok_or_else(|| vec![format!("Thiếu {name}.")])?;
        serde_json::from_slice(bytes).map_err(|e| vec![format!("{name} hỏng: {e}.")])
    }

    /// The names of the STEP files of `steps`, and what each holds, that `entries` do not call after
    /// `stem`: the project, the revision, and what else sets this package apart.
    pub fn misnamed(entries: &[FileEntry], steps: &[&str], stem: &str) -> Vec<String> {
        let mut wrong = Vec::new();
        for f in entries {
            let Some(holds) = f.holds.as_deref().filter(|h| steps.contains(h)) else {
                continue;
            };
            let due = step_name(stem, holds);
            if f.path != due {
                wrong.push(format!("{} phải mang tên {due}.", f.path));
            }
        }
        wrong
    }

    /// What of the files is other than `entries` say, and what of `entries` is other than one STEP
    /// file for each of `steps` and the files called `data`.
    pub fn amiss(&self, entries: &[FileEntry], steps: &[&str], data: &[&str]) -> Vec<String> {
        let mut wrong = Vec::new();
        let count = |due: &dyn Fn(&FileEntry) -> bool| entries.iter().filter(|f| due(f)).count();
        for holds in steps {
            if count(&|f| f.holds.as_deref() == Some(holds)) != 1 {
                wrong.push(format!("Cần đúng một tệp STEP của {holds}."));
            }
        }
        for name in data {
            if count(&|f| f.holds.is_none() && f.path == *name) != 1 {
                wrong.push(format!("Cần đúng một tệp {name}."));
            }
        }
        if wrong.is_empty() && entries.len() != steps.len() + data.len() {
            wrong.push("Manifest kê thêm tệp không thuộc gói này.".into());
        }
        for f in entries {
            match self.get(&f.path) {
                None => wrong.push(format!("Thiếu {}.", f.path)),
                Some(b) if sha256_hex(b) != f.sha256 || b.len() as u64 != f.bytes => {
                    wrong.push(format!("{} không khớp checksum.", f.path));
                }
                Some(_) => {}
            }
        }
        for (name, _) in &self.0 {
            if name != MANIFEST && !entries.iter().any(|f| f.path == *name) {
                wrong.push(format!("{name} không có trong manifest."));
            }
        }
        wrong
    }

    /// Whether the JSON file `name` says what is `found` here, see [`alike`].
    pub fn says(&self, name: &str, found: &Value) -> bool {
        let said = self.get(name).and_then(|b| serde_json::from_slice(b).ok());
        said.is_some_and(|said| alike(&said, found))
    }
}

/// Whether `said` in a package is what is `found` here. The machine that made it may work out the
/// last digits of a measure otherwise, so numbers are held to the tolerances the manifest states;
/// all else is the same or it is not.
pub fn alike(said: &Value, found: &Value) -> bool {
    match (said, found) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64(), b.as_f64());
            a.zip(b).is_some_and(|(a, b)| close(a, b))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            let same = |(k, v): (&String, &Value)| {
                let gap = a.get("gapMm").and_then(Value::as_f64);
                match (k.as_str(), gap) {
                    // Two sides that run along each other are nearest in many places, and which
                    // one is told is chance. Its ends are as far apart as the gap all the same.
                    ("span", Some(gap)) => b.contains_key(k) && spans(v, gap),
                    _ => b.get(k).is_some_and(|w| alike(v, w)),
                }
            };
            a.len() == b.len() && a.iter().all(same)
        }
        _ => said == found,
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= LENGTH_TOLERANCE.max(VOLUME_TOLERANCE * b.abs())
}

/// Whether the two ends in `v` are `gap` apart.
fn spans(v: &Value, gap: f64) -> bool {
    let ends = <[[f64; 3]; 2]>::deserialize(v);
    ends.is_ok_and(|[a, b]| {
        let far: f64 = a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum();
        close(far.sqrt(), gap)
    })
}
