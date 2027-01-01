//! LightDocks and digits saved to a file and brought in from one. The file is what the program
//! keeps of a project in its folder.

mod common;

use std::path::{Path, PathBuf};

use common::{Dir, Got, Running};
use lightdock::spec::DockSpec;
use morph_one::spec::DigitSpec;
use serde_json::{Value, json};

/// A kind of project: where it is, a figure to change with two values that are in range and one
/// that is not, and what a file saved of one is called.
struct Kind {
    at: &'static str,
    figure: (&'static str, &'static str),
    good: [f64; 2],
    bad: f64,
    tail: &'static str,
    page: &'static str,
}

const DOCKS: Kind = Kind {
    at: "docks",
    figure: ("shell", "height"),
    good: [30.0, 31.0],
    bad: 1e4,
    tail: ".lightdock.json",
    page: "LightDock",
};
const DIGITS: Kind = Kind {
    at: "digits",
    figure: ("bar", "gap"),
    good: [4.0, 5.0],
    bad: 1e4,
    tail: ".morph-one.json",
    page: "MORPH ONE",
};

impl Kind {
    /// The present figures in a file of this kind, and what goes with them.
    fn draft<'a>(&self, file: &'a mut Value) -> &'a mut Value {
        match self.at {
            "docks" => &mut file["draft"],
            _ => file,
        }
    }

    /// The code of the figures `spec`.
    fn code(&self, spec: &Value) -> String {
        let read = "figures of this kind";
        match self.at {
            "docks" => {
                let s: DockSpec = serde_json::from_value(spec.clone()).expect(read);
                lightdock::spec::content_hash(&s)
            }
            _ => {
                let s: DigitSpec = serde_json::from_value(spec.clone()).expect(read);
                morph_one::spec::content_hash(&s)
            }
        }
    }
}

fn said(got: &Got) -> String {
    String::from_utf8_lossy(&got.body).into_owned()
}

/// Asks as the page does for something that is to be done.
fn page(s: &Running, path: &str, body: Value) -> Value {
    let got = s.post(path, &body);
    assert!(got.status < 300, "{path}: {}", said(&got));
    got.json()
}

fn import(s: &Running, k: &Kind, file: &Value) -> Got {
    s.post(&format!("/api/{}/import", k.at), file)
}

fn stored(dir: &Dir, k: &Kind, id: &Value) -> PathBuf {
    let id = id.as_str().expect("an id");
    dir.0.join(k.at).join(format!("{id}.json"))
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A project with two revisions, a note on its draft, a step back, one forward, a package, and for
/// a dock a board marked as measured: what is stored of it.
fn full(s: &Running, k: &Kind) -> Value {
    let mut f = page(s, &format!("/api/{}", k.at), json!({ "name": "Gốc" }));
    let at = format!("/api/{}/{}", k.at, f["id"].as_str().expect("an id"));
    let change = |f: &Value, set: Value, note: Value| {
        let version = &f["version"];
        let body = json!({ "version": version, "set": set, "note": note });
        let p = page(s, &format!("{at}/propose"), body);
        let body = json!({ "version": version, "proposal": p["proposal"]["id"] });
        page(s, &format!("{at}/apply"), body)
    };
    let save = |f: &Value, name: &str| {
        let (version, code) = (&f["version"], &f["contentHash"]);
        let body = json!({ "version": version, "name": name, "contentHash": code });
        page(s, &format!("{at}/revisions"), body)
    };
    f = save(&f, "Một");
    let path = format!("{}.{}", k.figure.0, k.figure.1);
    let mut set = json!({ path.clone(): k.good[0] });
    if k.at == "docks" {
        set["measured.board"] = json!(true);
    }
    f = change(&f, set, json!("Ghi chú của R2"));
    f = save(&f, "Hai");
    f = change(&f, json!({ path: k.good[1] }), Value::Null);
    f = change(&f, json!({ "rules.source": "Xưởng" }), json!("Đang làm"));
    let body = json!({ "version": f["version"], "forward": false });
    let f = page(s, &format!("{at}/step"), body);
    let one = &f["revisions"][0];
    let mut body = json!({ "revision": one["id"], "contentHash": one["contentHash"] });
    if k.at == "digits" {
        body["stand"] = json!({ "mask": 127 });
    }
    let got = s.post(&format!("{at}/export"), &body);
    assert_eq!(got.status, 200, "{}", said(&got));
    s.get(&at).json()
}

#[test]
fn a_file_saved_from_the_page_opens_as_a_project_of_its_own_and_is_left_as_it_was() {
    for k in [&DOCKS, &DIGITS] {
        let dir = Dir::new();
        let s = Running::plain(&dir);
        let f = full(&s, k);
        let own = format!("/api/{}/{}", k.at, f["id"].as_str().expect("an id"));

        let got = s.get(&format!("{own}/file"));
        assert_eq!(got.status, 200, "{}", said(&got));
        let name = got.header("Content-Disposition").expect("a name");
        assert_eq!(name, format!("attachment; filename=\"Goc{}\"", k.tail));
        // It is the very file of the data folder, so either will do.
        let source = stored(&dir, k, &f["id"]);
        assert_eq!(got.body, read(&source));
        let was = got.json();
        assert_eq!(was["exports"].as_array().map(Vec::len), Some(1));

        // Two copies, for each time is another project. The second comes with the mark that some
        // editors put before a file.
        let one = import(&s, k, &was);
        assert_eq!(one.status, 201, "{}", said(&one));
        let host = format!("Host: 127.0.0.1:{}", s.port);
        let marked = [b"\xef\xbb\xbf".as_slice(), &got.body].concat();
        let two = s.raw(
            &format!("POST /api/{}/import", k.at),
            &[&host, "Content-Type: application/json"],
            &marked,
        );
        assert_eq!(two.status, 201, "{}", said(&two));
        let (one, two) = (one.json(), two.json());
        assert_eq!(
            (&one["name"], &two["name"]),
            (&json!("Gốc (2)"), &json!("Gốc (3)"))
        );
        assert_ne!(one["id"], two["id"]);
        assert_ne!(one["id"], f["id"]);
        for copy in [&one, &two] {
            assert_eq!(copy["version"], 1);
            assert_eq!(copy["exports"], json!([]));
            let log = copy["log"].as_array().expect("a list");
            assert_eq!(log.len(), 1);
            assert_eq!(
                (&log[0]["by"], &log[0]["what"], &log[0]["version"]),
                (&json!("browser"), &json!("Mở từ tệp"), &json!(1))
            );
            // The answer is what opening it gives, and all else is as it was.
            let mut opened = s
                .get(&format!(
                    "/api/{}/{}",
                    k.at,
                    copy["id"].as_str().expect("an id")
                ))
                .json();
            let mut told = copy.clone();
            for v in [&mut opened, &mut told] {
                v["evaluation"]["milliseconds"] = Value::Null;
            }
            assert_eq!(told, opened);
            let mut now: Value =
                serde_json::from_slice(&read(&stored(&dir, k, &copy["id"]))).expect("JSON");
            let mut then = was.clone();
            for v in [&mut now, &mut then] {
                let v = v.as_object_mut().expect("an object");
                v.retain(|part, _| {
                    !["id", "version", "savedAt", "name", "log", "exports"].contains(&part.as_str())
                });
            }
            assert_eq!(now, then);
        }
        let steps = |v: &Value| {
            (
                v["undo"].as_array().map(Vec::len),
                v["redo"].as_array().map(Vec::len),
            )
        };
        assert_eq!(steps(&one), (Some(2), Some(1)));
        if k.at == "docks" {
            // The user's own word on a part is part of what was saved, and of its code.
            assert_eq!(one["draft"]["spec"]["measured"]["board"], true);
            assert_eq!(
                one["revisions"][1]["contentHash"],
                f["revisions"][1]["contentHash"]
            );
        }
        assert_eq!(read(&source), got.body, "the file it came from was written");

        // The copy goes on by itself: a step forward, and the next revision.
        let copy = format!("/api/{}/{}", k.at, one["id"].as_str().expect("an id"));
        let on = page(
            &s,
            &format!("{copy}/step"),
            json!({ "version": 1, "forward": true }),
        );
        let body = json!({ "version": 2, "name": "Ba", "contentHash": on["contentHash"] });
        let on = page(&s, &format!("{copy}/revisions"), body);
        assert_eq!(on["revisions"][2]["id"], "R3");
        assert_eq!(read(&source), got.body);
    }
}

#[test]
fn a_file_that_does_not_hold_together_is_refused_and_leaves_nothing() {
    type Way<'a> = (&'a str, &'a str, Box<dyn Fn(&mut Value) + 'a>);
    for k in [&DOCKS, &DIGITS] {
        let dir = Dir::new();
        let s = Running::plain(&dir);
        let f = full(&s, k);
        let own = format!("/api/{}/{}/file", k.at, f["id"].as_str().expect("an id"));
        let good = s.get(&own).json();
        let (group, name) = k.figure;
        // A revision with the figure at `to`, under the code that goes with it.
        let recoded = |v: &mut Value, to: f64| {
            let r = &mut v["revisions"][0];
            r["spec"][group][name] = json!(to);
            r["contentHash"] = json!(k.code(&r["spec"]));
        };
        let many = |v: &mut Value, list: &str, n: usize| {
            let one = v[list][0].clone();
            v[list] = json!(vec![one; n]);
        };
        let ways: Vec<Way> = vec![
            // Not of the shape.
            ("malformed", "a field", Box::new(|v| v["draftt"] = json!(1))),
            (
                "malformed",
                "a figure more",
                Box::new(|v| k.draft(v)["spec"][group]["slot"] = json!(1)),
            ),
            (
                "malformed",
                "a field of a revision",
                Box::new(|v| v["revisions"][1]["approved"] = json!(true)),
            ),
            (
                "malformed",
                "a field of a step",
                Box::new(|v| v["undo"][0]["by"] = json!("x")),
            ),
            (
                "malformed",
                "a figure in words",
                Box::new(|v| k.draft(v)["spec"][group][name] = json!("30")),
            ),
            (
                "malformed",
                "a figure less",
                Box::new(|v| {
                    let group = k.draft(v)["spec"][group].as_object_mut();
                    group.expect("an object").remove(name);
                }),
            ),
            (
                "malformed",
                "no name",
                Box::new(|v| {
                    v.as_object_mut().expect("an object").remove("name");
                }),
            ),
            (
                "newerSchema",
                "a later form",
                Box::new(|v| v["schemaVersion"] = json!(2)),
            ),
            // Out of range, wherever it stands.
            (
                "inconsistent",
                "the draft",
                Box::new(|v| k.draft(v)["spec"][group][name] = json!(k.bad)),
            ),
            (
                "inconsistent",
                "a step back",
                Box::new(|v| v["undo"][0]["spec"][group][name] = json!(k.bad)),
            ),
            (
                "inconsistent",
                "a step forward",
                Box::new(|v| v["redo"][0]["spec"][group][name] = json!(-1.0)),
            ),
            (
                "inconsistent",
                "a revision",
                Box::new(|v| recoded(v, k.bad)),
            ),
            (
                "inconsistent",
                "the source",
                Box::new(|v| k.draft(v)["spec"]["rules"]["source"] = json!("x".repeat(500))),
            ),
            // The codes, the order and the parents of revisions.
            (
                "inconsistent",
                "an altered revision",
                Box::new(|v| v["revisions"][0]["spec"][group][name] = json!(k.good[1])),
            ),
            (
                "inconsistent",
                "an altered code",
                Box::new(|v| v["revisions"][0]["contentHash"] = json!("0".repeat(64))),
            ),
            (
                "inconsistent",
                "one id twice",
                Box::new(|v| v["revisions"][1]["id"] = json!("R1")),
            ),
            (
                "inconsistent",
                "a gap",
                Box::new(|v| v["revisions"][1]["id"] = json!("R3")),
            ),
            (
                "inconsistent",
                "an id of another kind",
                Box::new(|v| v["revisions"][1]["id"] = json!("<b>")),
            ),
            (
                "inconsistent",
                "its own parent",
                Box::new(|v| v["revisions"][0]["parent"] = json!("R1")),
            ),
            (
                "inconsistent",
                "a later parent",
                Box::new(|v| v["revisions"][0]["parent"] = json!("R2")),
            ),
            (
                "inconsistent",
                "the draft's parent",
                Box::new(|v| k.draft(v)["parent"] = json!("R9")),
            ),
            (
                "inconsistent",
                "a step's parent",
                Box::new(|v| v["undo"][0]["parent"] = json!("R9")),
            ),
            // Names, notes and what is said of a revision.
            (
                "inconsistent",
                "an empty name",
                Box::new(|v| v["name"] = json!(" ")),
            ),
            (
                "inconsistent",
                "a long name",
                Box::new(|v| v["name"] = json!("x".repeat(81))),
            ),
            (
                "inconsistent",
                "one name twice",
                Box::new(|v| v["revisions"][1]["name"] = json!("Một")),
            ),
            (
                "inconsistent",
                "a name on two lines",
                Box::new(|v| v["revisions"][1]["name"] = json!("a\nb")),
            ),
            (
                "inconsistent",
                "a long note",
                Box::new(|v| v["revisions"][1]["note"] = json!("x".repeat(601))),
            ),
            (
                "inconsistent",
                "a long note on the draft",
                Box::new(|v| k.draft(v)["note"] = json!("x".repeat(601))),
            ),
            (
                "inconsistent",
                "a long step",
                Box::new(|v| v["undo"][0]["label"] = json!("x".repeat(161))),
            ),
            (
                "inconsistent",
                "no such standing",
                Box::new(|v| v["revisions"][0]["status"] = json!("certified")),
            ),
            (
                "inconsistent",
                "no time",
                Box::new(|v| v["revisions"][0]["createdAt"] = json!("hôm qua")),
            ),
            (
                "inconsistent",
                "nobody",
                Box::new(|v| v["revisions"][0]["by"] = json!("x".repeat(61))),
            ),
            // More than a project can hold.
            (
                "inconsistent",
                "revisions",
                Box::new(|v| many(v, "revisions", 201)),
            ),
            (
                "inconsistent",
                "steps back",
                Box::new(|v| many(v, "undo", 101)),
            ),
            (
                "inconsistent",
                "steps forward",
                Box::new(|v| many(v, "redo", 101)),
            ),
            (
                "inconsistent",
                "packages",
                Box::new(|v| many(v, "exports", 201)),
            ),
            ("inconsistent", "changes", Box::new(|v| many(v, "log", 201))),
        ];
        for (code, what, alter) in &ways {
            let mut v = good.clone();
            alter(&mut v);
            let got = import(&s, k, &v);
            assert_eq!(
                (got.status, got.code().as_str()),
                (422, *code),
                "{}: {what}: {}",
                k.at,
                said(&got)
            );
        }
        let all = std::fs::read_dir(dir.0.join(k.at)).expect("the folder");
        assert_eq!(all.count(), 1, "a refused file left something");
        // The file itself is good.
        assert_eq!(import(&s, k, &good).status, 201);
    }
}

#[test]
fn a_file_of_another_kind_is_sent_to_its_own_page() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let plate = page(&s, "/api/projects", json!({ "kind": "sample" }));
    // As they are begun, with no revision yet.
    let [dock, digit] =
        [&DOCKS, &DIGITS].map(|k| page(&s, &format!("/api/{}", k.at), json!({ "name": "Gốc" })));
    let file = |k: &Kind, f: &Value| {
        let id = f["id"].as_str().expect("an id");
        s.get(&format!("/api/{}/{id}/file", k.at)).json()
    };
    let (dock, digit) = (file(&DOCKS, &dock), file(&DIGITS, &digit));
    for (to, from, name) in [
        (&DOCKS, &plate["project"], "Plate Studio"),
        (&DOCKS, &plate, "Plate Studio"),
        (&DOCKS, &digit, DIGITS.page),
        (&DIGITS, &plate["project"], "Plate Studio"),
        (&DIGITS, &dock, DOCKS.page),
    ] {
        let got = import(&s, to, from);
        assert_eq!((got.status, got.code().as_str()), (422, "malformed"));
        let words = got.json()["error"]["message"].to_string();
        assert!(words.contains(&format!("trang {name}")), "{words}");
    }
    for own in [&dock, &digit] {
        let got = s.post("/api/projects/import", own);
        assert_eq!((got.status, got.code().as_str()), (422, "malformed"));
    }
    for (k, own) in [(&DOCKS, &dock), (&DIGITS, &digit)] {
        assert_eq!(import(&s, k, own).status, 201);
    }
    // And what is no project at all.
    let host = format!("Host: 127.0.0.1:{}", s.port);
    let head = [host.as_str(), "Content-Type: application/json"];
    for k in [&DOCKS, &DIGITS] {
        let path = format!("POST /api/{}/import", k.at);
        for text in [
            &b""[..],
            b"{\"id\": \"d-",
            b"\xff\xfe\x00",
            b"[]",
            b"7",
            b"{\"hello\":1}",
        ] {
            let got = s.raw(&path, &head, text);
            assert_eq!((got.status, got.code().as_str()), (422, "malformed"));
        }
        // More than a body may be: 16 MiB.
        let got = s.raw(&path, &head, &vec![b' '; 17 * 1024 * 1024]);
        assert_eq!((got.status, got.code().as_str()), (413, "tooLarge"));
        let host = [host.as_str(), "Content-Type: text/plain"];
        assert_eq!(s.raw(&path, &host, dock.to_string().as_bytes()).status, 415);
    }
}

/// A program could give itself any mark or lock of the user's by way of a file.
#[test]
fn a_program_can_neither_bring_a_file_in_nor_take_one() {
    for k in [&DOCKS, &DIGITS] {
        let dir = Dir::new();
        let s = Running::plain(&dir);
        let f = full(&s, k);
        let id = f["id"].as_str().expect("an id");
        let file = s.get(&format!("/api/{}/{id}/file", k.at)).json();
        let ask = |method: &str, path: String, body: &Value| {
            let got = s.program("mcp:thử", "1", method, &path, body);
            (got.status, got.code())
        };
        let no = (404, "notFound".to_string());
        assert_eq!(ask("POST", format!("{}/import", k.at), &file), no);
        assert_eq!(ask("GET", format!("{}/{id}/file", k.at), &Value::Null), no);
    }
}
