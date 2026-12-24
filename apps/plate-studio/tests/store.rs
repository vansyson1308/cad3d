//! Projects on the disk: a write that fails leaves the last good one, and a file the app cannot
//! read is left alone.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{Dir, FullDisk};
use plate_studio::approval::Trail;
use plate_studio::project::Project;
use plate_studio::store::{Act, RealDisk, Store, StoreError, Stored};

fn store(dir: &Dir) -> Store {
    Store::open(&dir.0, Box::new(RealDisk)).expect("it opens")
}

fn sample(s: &Store) -> Result<Stored, StoreError> {
    let p = Project::sample();
    let trail = Trail::made_up(&p);
    s.create(p, trail, &by())
}

fn by() -> Act {
    Act::new("a test", "a change")
}

#[test]
fn what_is_written_is_read_back_to_the_bit() {
    let dir = Dir::new();
    let mut p = Project::sample();
    p.draft.spec.b.pitch_x = 0.1 + 0.2;
    p.draft.spec.a.center_x = 1.0 / 3.0;
    let made = store(&dir)
        .create(p, Trail::default(), &by())
        .expect("it is stored");
    let read = store(&dir).load(&made.id).expect("it opens");
    assert_eq!(read, made);
    assert_eq!(
        read.project.draft.spec.b.pitch_x.to_bits(),
        (0.1f64 + 0.2).to_bits()
    );
}

#[test]
fn a_full_disk_keeps_the_last_good_file() {
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let s = Store::open(&dir.0, Box::new(FullDisk(Arc::clone(&full)))).expect("it opens");
    let made = sample(&s).expect("it is stored");
    full.store(true, Ordering::SeqCst);
    let got = s.change(&made.id, 1, &by(), |p| {
        p.project.draft.spec.b.pitch_x = 66.0;
        Ok(())
    });
    assert!(matches!(got, Err(StoreError::Io(e)) if e.kind() == std::io::ErrorKind::StorageFull));
    assert!(sample(&s).is_err());
    assert_eq!(s.load(&made.id).expect("still there"), made);
    assert_eq!(dir.projects().len(), 1);
}

#[test]
fn a_damaged_file_is_listed_with_its_fault_and_left_as_it_is() {
    let dir = Dir::new();
    let s = store(&dir);
    let good = sample(&s).expect("it is stored");
    let bad = sample(&s).expect("it is stored");
    let path = dir.0.join("projects").join(format!("{}.json", bad.id));
    let text = std::fs::read_to_string(&path).expect("the file");
    // One digit of a saved revision changed by hand.
    let altered = text.replacen("\"pitchX\": 60.0", "\"pitchX\": 61.0", 1);
    assert_ne!(altered, text);
    for content in [altered.as_str(), &text[..text.len() / 2], ""] {
        std::fs::write(&path, content).expect("written");
        assert!(matches!(s.load(&bad.id), Err(StoreError::Damaged(_))));
        let list = s.list().expect("the list");
        assert_eq!(list.len(), 2);
        let problem = |id: &str| {
            list.iter()
                .find(|l| l.id == id)
                .expect("listed")
                .problem
                .clone()
        };
        assert!(problem(&bad.id).is_some());
        assert_eq!(problem(&good.id), None);
        assert!(s.change(&bad.id, 1, &by(), |_| Ok(())).is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("the file"), content);
    }
}

#[test]
fn a_change_that_is_refused_changes_nothing() {
    let dir = Dir::new();
    let s = store(&dir);
    let made = sample(&s).expect("it is stored");
    let got = s.change(&made.id, 1, &by(), |p| {
        p.project.name = "khác".into();
        Err("không".into())
    });
    assert!(matches!(got, Err(StoreError::Refused(m)) if m == "không"));
    assert!(matches!(
        s.change(&made.id, 5, &by(), |_| Ok(())),
        Err(StoreError::Conflict { current: 1, .. })
    ));
    assert_eq!(s.load(&made.id).expect("still there"), made);
}

#[test]
fn an_id_is_never_a_path() {
    let dir = Dir::new();
    let s = store(&dir);
    std::fs::write(dir.0.join("secret.json"), "{}").expect("written");
    for id in [
        "../secret",
        "p-../../secret",
        "p-zzzzzzzzzzzz",
        "",
        "p-0123456789abcdef",
    ] {
        assert!(matches!(s.load(id), Err(StoreError::NotFound)), "{id}");
    }
}

#[test]
fn one_folder_has_one_app_at_a_time() {
    let dir = Dir::new();
    let first = store(&dir);
    let second = Store::open(&dir.0, Box::new(RealDisk));
    assert!(second.is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock));
    drop(first);
    assert!(Store::open(&dir.0, Box::new(RealDisk)).is_ok());
}
