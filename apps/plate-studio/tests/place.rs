//! Two programs on one folder at the same moment.

mod common;

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;

use common::Dir;
use plate_studio::store::{RealDisk, Store, place};

/// An approval holds in the folder it was given in. Two names that are no text read alike, with the
/// same mark in place of what cannot be read, and are two folders all the same.
#[cfg(target_os = "linux")]
#[test]
fn two_folders_whose_names_are_no_text_are_two_places() {
    use std::os::unix::ffi::OsStrExt;
    let dir = Dir::new();
    let [one, two] = [&b"kho-\xfe"[..], b"kho-\xff"].map(|name| {
        let at = dir.0.join(std::ffi::OsStr::from_bytes(name));
        std::fs::create_dir(&at).expect("made");
        place(&at)
    });
    assert_ne!(one, two);
    assert_eq!(
        one,
        place(&dir.0.join(std::ffi::OsStr::from_bytes(b"kho-\xfe")))
    );
}

#[test]
fn a_program_that_starts_while_another_opens_or_closes_the_folder_waits_for_it() {
    let dir = Dir::new();
    // It has the folder and no address yet, as a program has that is only just opening it.
    let other = Store::open(&dir.0, Box::new(RealDisk)).expect("it opens");
    let mut child = Command::new(env!("CARGO_BIN_EXE_plate-studio"))
        .args(["--no-open", "--port", "0", "--data-dir"])
        .arg(&dir.0)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("it starts");
    std::thread::sleep(Duration::from_millis(500));
    drop(other);
    let mut said = String::new();
    let out = child.stdout.take().expect("piped");
    let heard = BufReader::new(out).read_line(&mut said);
    let _ = child.kill();
    let _ = child.wait();
    heard.expect("text");
    assert!(said.contains("đang chạy tại http://127.0.0.1:"), "{said}");
}
