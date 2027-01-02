//! Two programs on one folder at the same moment.

mod common;

use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::Dir;
use plate_studio::http::ask;
use plate_studio::place::{Host, Own};
use plate_studio::store::{RealDisk, Store};

/// An approval holds in the folder it was given in. Two names that are no text read alike, with the
/// same mark in place of what cannot be read, and are two folders all the same.
#[cfg(target_os = "linux")]
#[test]
fn two_folders_whose_names_are_no_text_are_two_places() {
    use plate_studio::store::place;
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
fn without_a_folder_to_keep_projects_in_it_ends_and_makes_none_where_it_was_started() {
    let dir = Dir::new();
    let mut c = Command::new(env!("CARGO_BIN_EXE_plate-studio"));
    c.args(["--no-open", "--port", "0"]).current_dir(&dir.0);
    c.env_clear().stdin(Stdio::null());
    if let Some(root) = std::env::var_os("SystemRoot") {
        c.env("SystemRoot", root);
    }
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().expect("it starts");
    for _ in 0..100 {
        if child.try_wait().expect("it can be asked").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let out = child.wait_with_output().expect("it ended");
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!out.status.success() && said.contains("--data-dir"));
    assert!(out.stdout.is_empty(), "it opened a folder");
    let left = std::fs::read_dir(&dir.0).expect("a folder").count();
    assert_eq!(left, 0, "it wrote where it was started");
}

/// A browser opens lines that it may never use, and a page is closed by closing the program.
#[test]
fn a_line_on_which_nothing_is_asked_does_not_hold_the_workbench_open() {
    let dir = Dir::new();
    let own = |port| Own {
        port: Some(port),
        ..Own::default()
    };
    let host = Host::open(&dir.0, own(0)).expect("the folder is free");
    let port = host.port();
    let idle = TcpStream::connect(("127.0.0.1", port)).expect("it listens");
    // Lines are taken in the order in which they come, so that one is in by now.
    ask(port, "GET", "/api/meta", &[], None, Duration::from_secs(30)).expect("an answer");
    let from = Instant::now();
    drop(host);
    let took = from.elapsed();
    assert!(took < Duration::from_secs(5), "it ended after {took:?}");
    // The folder and the address are free at once, though the line is still there.
    drop(Host::open(&dir.0, own(port)).expect("both are free"));
    drop(idle);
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
