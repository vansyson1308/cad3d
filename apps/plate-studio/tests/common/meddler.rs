//! A program that pays no heed to the folder's lock, as one that synchronises folders or puts a copy
//! back. What it does it does at a moment the test picks, so nothing here waits or hopes.

#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use plate_studio::store::{Disk, RealDisk};

type Deed = Box<dyn FnOnce(&Path) + Send>;
type Swap = Box<dyn FnOnce(&Path, &Path) -> io::Result<()> + Send>;

/// The disk of the workbench, with the other program at it.
#[derive(Clone, Default)]
pub struct Meddler {
    early: Arc<Mutex<Option<Deed>>>,
    late: Arc<Mutex<Vec<Swap>>>,
}

impl Meddler {
    /// Has `deed` done to the file that is written next, once the new version of it lies whole
    /// beside it: after the workbench has read the file, and before it looks at it again.
    pub fn next(&self, deed: impl FnOnce(&Path) + Send + 'static) {
        *self.early.lock().expect("whole") = Some(Box::new(deed));
    }

    /// Has `swap` take the place of the next rename that puts a file where another is: after the last
    /// look at that one. A second goes with the rename after.
    pub fn at_the_rename(
        &self,
        swap: impl FnOnce(&Path, &Path) -> io::Result<()> + Send + 'static,
    ) {
        self.late.lock().expect("whole").insert(0, Box::new(swap));
    }

    /// Whether something is still to be done.
    pub fn waits(&self) -> bool {
        self.early.lock().expect("whole").is_some() || !self.late.lock().expect("whole").is_empty()
    }
}

impl Disk for Meddler {
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        RealDisk.write(path, bytes)?;
        // The last file of an earlier form goes aside first: it is not what is to be written over.
        if path.components().any(|c| c.as_os_str() == "backup") {
            return Ok(());
        }
        let deed = self.early.lock().expect("whole").take();
        if let Some(deed) = deed {
            // A picture has no ending to its name.
            let of_a_picture = path.parent().is_some_and(|p| p.ends_with("images"));
            deed(&path.with_extension(if of_a_picture { "" } else { "json" }));
        }
        Ok(())
    }

    fn replace(&self, beside: &Path, path: &Path) -> io::Result<()> {
        let swap = self.late.lock().expect("whole").pop();
        match swap {
            Some(swap) => swap(beside, path),
            None => RealDisk.replace(beside, path),
        }
    }
}

/// Puts `bytes` in the place of the file at `path`, as a program that synchronises folders does.
pub fn put_in_place(path: &Path, bytes: &[u8]) {
    let own = path.with_extension("theirs");
    fs::write(&own, bytes).expect("written");
    fs::rename(&own, path).expect("in place");
}
