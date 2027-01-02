//! Who gave the figures of a declared model: told only where there is something to show for it, kept
//! beside the model, gone with the value it was of, and in the way of nothing that held before.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use common::meddler::{Meddler, put_in_place};
use common::person::{Person, json_of};
use common::{Dir, Got, Running};
use plate_studio::kernel::Springrep;
use serde_json::{Value, json};

const STAND: &str = include_str!("../../parametric/tests/fixtures/stand-r1.json");

fn stand() -> Value {
    serde_json::from_str(STAND).expect("JSON")
}

fn text(got: &Got) -> String {
    String::from_utf8_lossy(&got.body).into_owned()
}

/// The stand as a project, and a program at it.
struct On<'a> {
    s: &'a Running,
    id: String,
    file: PathBuf,
}

impl<'a> On<'a> {
    fn new(s: &'a Running, dir: &Dir, more: Value) -> On<'a> {
        let mut body = json!({ "name": "Giá đỡ thử", "model": stand() });
        for (k, v) in more.as_object().expect("an object") {
            body[k] = v.clone();
        }
        let made = s.program("mcp:thử", "1", "POST", "models", &body);
        assert_eq!(made.status, 201, "{}", text(&made));
        On::at(s, dir, made.json()["id"].as_str().expect("an id"))
    }

    fn at(s: &'a Running, dir: &Dir, id: &str) -> On<'a> {
        let file = dir.0.join("models").join(format!("{id}.json"));
        let id = id.into();
        On { s, id, file }
    }

    fn post(&self, what: &str, body: &Value) -> Got {
        let path = format!("models/{}/{what}", self.id);
        self.s.program("mcp:thử", "1", "POST", &path, body)
    }

    fn ok(&self, what: &str, body: &Value) -> Value {
        let got = self.post(what, body);
        assert!(got.status < 300, "{what}: {}", text(&got));
        got.json()
    }

    fn open(&self) -> Value {
        self.s.get(&format!("/api/models/{}", self.id)).json()
    }

    fn version(&self) -> u64 {
        self.open()["version"].as_u64().expect("a version")
    }

    /// A program's change of `set`, with what it says of who gave the values.
    fn change(&self, set: Value, sources: Value) -> Value {
        let body = json!({ "version": self.version(), "set": set, "sources": sources });
        let q = self.ok("propose", &body);
        self.ok("apply", &apply(&q))
    }

    fn stored(&self) -> Value {
        serde_json::from_slice(&self.read()).expect("JSON")
    }

    fn read(&self) -> Vec<u8> {
        fs::read(&self.file).expect("the file")
    }
}

fn apply(q: &Value) -> Value {
    json!({ "proposal": q["proposal"]["id"], "version": q["proposal"]["baseVersion"] })
}

fn by_user(words: &str) -> Value {
    json!({ "by": "user", "evidence": words })
}

/// Who is told to have given the value of parameter `id`.
fn source<'a>(v: &'a Value, id: &str) -> &'a Value {
    &v["valueOrigins"][format!("parameters.{id}")]["source"]
}

/// The parameters something is known of.
fn known(v: &Value) -> BTreeSet<String> {
    let all = v["valueOrigins"].as_object().expect("told");
    let known = all.iter().filter(|(_, o)| o["source"]["by"] != "unknown");
    known
        .map(|(k, _)| k.trim_start_matches("parameters.").to_string())
        .collect()
}

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|n| (*n).into()).collect()
}

#[test]
fn what_nobody_showed_is_unknown_and_nothing_is_written_of_it() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(&s, &dir, json!({}));
    let now = a.open();
    let unknown = json!({ "by": "unknown" });
    assert_eq!(
        now["valueOrigins"]["parameters.D"],
        json!({ "how": "direct", "source": unknown })
    );
    assert_eq!(
        now["valueOrigins"]["parameters.pitch"],
        json!({ "how": "expression", "uses": ["N"], "source": unknown })
    );
    let model = now["draft"]["model"]["parameters"]
        .as_object()
        .expect("some");
    assert_eq!(
        now["valueOrigins"].as_object().expect("told").len(),
        model.len()
    );
    // A change that says nothing leaves the file in the form it always had, whoever makes it: a
    // name such as user is no evidence either.
    a.change(json!({ "parameters.D.value": 22 }), json!({}));
    let path = format!("models/{}/propose", a.id);
    let set = json!({ "version": 2, "set": { "parameters.x.value": -5 } });
    let q = s.program("user", "1", "POST", &path, &set).json();
    let path = format!("models/{}/apply", a.id);
    let now = s.program("user", "1", "POST", &path, &apply(&q)).json();
    assert_eq!((&now["version"], known(&now)), (&json!(3), names(&[])));
    let kept = String::from_utf8(a.read()).expect("text");
    assert!(!kept.contains("sources"), "{kept}");
}

#[test]
fn what_a_program_says_is_kept_as_what_it_said_until_the_value_changes() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let plain = On::new(&s, &dir, json!({}));
    let words = "tin nhắn đầu: lỗ giữa 20 mm";
    let more = json!({ "name": "Có nguồn", "sources": {
        "parameters.D": by_user(words),
        "parameters.pitch": { "by": "agent", "evidence": "chia đều  cho N\n" },
    } });
    let a = On::new(&s, &dir, more);
    let now = a.open();
    // It is no content: with it and without it is one model.
    assert_eq!(now["contentHash"], plain.open()["contentHash"]);
    assert_eq!(known(&now), names(&["D", "pitch"]));
    let of = source(&now, "D");
    assert_eq!(of["by"], "user");
    assert_eq!(
        (&of["evidence"]["kind"], &of["evidence"]["words"]),
        (&json!("told"), &json!(words))
    );
    assert_eq!(of["evidence"]["version"], 1);
    assert!(
        of["evidence"]["at"]
            .as_str()
            .is_some_and(|t| t.ends_with('Z')),
        "{of}"
    );
    let first = of.clone();
    assert_eq!(source(&now, "pitch")["evidence"]["words"], "chia đều cho N");
    assert_eq!(now["valueOrigins"]["parameters.pitch"]["how"], "expression");

    // Another value of N, with nothing said: N was unknown and is, and the formula is still the one
    // that was said something of, though it comes to something else.
    let now = a.change(json!({ "parameters.N.value": 7 }), json!({}));
    assert_eq!(known(&now), names(&["D", "pitch"]));

    // Nothing is said of the new value, so nothing is known of it, and the proposal says so.
    let body = json!({ "version": 2, "set": { "parameters.D.value": 22 } });
    let q = a.ok("propose", &body);
    assert_eq!(source(&q["proposal"], "D"), &json!({ "by": "unknown" }));
    let said = q["proposal"]["warnings"].to_string();
    assert!(said.contains("Nguồn của D trở về chưa rõ"), "{said}");
    let now = a.ok("apply", &apply(&q));
    assert_eq!(known(&now), names(&["pitch"]));
    // Neither is it known again where the value comes back by itself.
    let now = a.change(json!({ "parameters.D.value": 20 }), json!({}));
    assert_eq!(known(&now), names(&["pitch"]));

    // Back and forth, each state has what was known of it then.
    let step = |forward: bool| {
        let body = json!({ "version": a.version(), "forward": forward });
        a.ok("step", &body)
    };
    assert_eq!(known(&step(false)), names(&["pitch"]));
    let back = step(false);
    assert_eq!(source(&back, "D"), &first);
    assert_eq!(known(&step(true)), names(&["pitch"]));

    // Said with the change, it is shown before it is made, without a time, and has one after.
    let set = json!({ "parameters.D.value": 24 });
    let sources = json!({ "parameters.D": by_user("đổi thành 24") });
    let body = json!({ "version": a.version(), "set": set, "sources": sources });
    let q = a.ok("propose", &body);
    let version = q["proposal"]["baseVersion"].as_u64().expect("one") + 1;
    assert_eq!(
        source(&q["proposal"], "D"),
        &json!({ "by": "user", "evidence": { "kind": "told", "words": "đổi thành 24", "version": version } })
    );
    let said = q["proposal"]["warnings"].to_string();
    assert!(
        said.contains("Nguồn của D là lời chương trình khai"),
        "{said}"
    );
    let look = a.ok("evaluate", &json!({ "proposal": q["proposal"]["id"] }));
    assert_eq!(look["valueOrigins"], q["proposal"]["valueOrigins"]);
    assert_eq!(a.open()["version"], version - 1, "nothing is stored yet");
    let now = a.ok("apply", &apply(&q));
    let at = &source(&now, "D")["evidence"];
    assert_eq!(
        (&at["version"], &now["version"]),
        (&json!(version), &json!(version))
    );
    assert!(at["at"].is_string(), "{at}");
    // The same word to apply again says it is done, and writes nothing.
    let was = a.read();
    assert_eq!(a.ok("apply", &apply(&q))["applied"]["already"], true);
    assert!(a.read() == was);
}

/// Said by a page, by a program that takes its address, and by one that takes part of its headers.
#[test]
fn only_what_is_typed_and_applied_on_the_page_is_the_users_by_the_servers_own_word() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(&s, &dir, json!({}));
    let set = |v: Value| json!({ "version": a.version(), "set": v });

    // The page of approval was never opened here: the first change gives the browser its session.
    let person = Person::at(s.port);
    let body = set(json!({ "parameters.D.value": 22, "parameters.x.value": -6 }));
    let said = person.send(&a.id, "propose", &body);
    assert_eq!(said.status, 200);
    assert!(person.cookie().starts_with("approve-"));
    let q = json_of(&said);
    let said = person.send(&a.id, "apply", &apply(&q));
    let now = json_of(&said);
    // Only of the one that is another value now.
    assert_eq!(known(&now), names(&["D"]));
    let of = source(&now, "D").clone();
    assert_eq!(
        (
            &of["by"],
            &of["evidence"]["kind"],
            &of["evidence"]["version"]
        ),
        (&json!("user"), &json!("page"), &json!(2))
    );
    assert!(of["evidence"]["at"].is_string());
    assert_eq!(a.stored()["sources"]["D"]["kind"], "page");
    let page = names(&["D"]);

    // A program's change that the page is made to apply is not typed there.
    let q = a.ok("propose", &set(json!({ "parameters.x.value": -5 })));
    let said = person.send(&a.id, "apply", &apply(&q));
    assert_eq!(said.status, 200);
    assert_eq!(known(&json_of(&said)), page);

    // Neither is one of the page that a program applies.
    let q = json_of(&person.send(&a.id, "propose", &set(json!({ "parameters.y.value": 4 }))));
    assert_eq!(source(&q["proposal"], "y")["evidence"]["kind"], "page");
    let now = a.ok("apply", &apply(&q));
    assert_eq!(known(&now), page);

    // The address of the page without what a browser sends with it, then with that and no session.
    let at = |what: &str| format!("/api/models/{}/{what}", a.id);
    let q = s
        .post(&at("propose"), &set(json!({ "parameters.base.value": 9 })))
        .json();
    assert_eq!(source(&q["proposal"], "base")["by"], "unknown");
    let now = s.post(&at("apply"), &apply(&q)).json();
    assert_eq!((&now["version"], known(&now)), (&json!(5), page.clone()));
    let origin = format!("Origin: http://127.0.0.1:{}", s.port);
    let host = format!("Host: 127.0.0.1:{}", s.port);
    let forged = |what: &str, body: &Value, more: &[&str]| {
        let mut head = vec![
            host.as_str(),
            origin.as_str(),
            "Content-Type: application/json",
        ];
        head.extend(more);
        s.raw(
            &format!("POST {}", at(what)),
            &head,
            body.to_string().as_bytes(),
        )
    };
    let q = forged(
        "propose",
        &set(json!({ "parameters.flange.value": 7 })),
        &["Cookie: approve-1=0123456789abcdef"],
    )
    .json();
    let now = forged("apply", &apply(&q), &["Cookie: approve-1=0123456789abcdef"]).json();
    assert_eq!((&now["version"], known(&now)), (&json!(6), page.clone()));
    // Another site's page is none of ours, whatever cookie the browser has.
    let theirs = s.raw(
        &format!("POST {}", at("propose")),
        &[
            &host,
            "Origin: http://127.0.0.1:1",
            "Content-Type: application/json",
        ],
        set(json!({ "parameters.flange.value": 8 }))
            .to_string()
            .as_bytes(),
    );
    if theirs.status == 200 {
        let q = theirs.json();
        assert_eq!(source(&q["proposal"], "flange")["by"], "unknown");
        assert_eq!(theirs.header("Set-Cookie"), None);
    }

    // What a program says of a value the server saw typed does not take its place.
    let sources = json!({ "parameters.D": { "by": "agent", "evidence": "tôi chọn" } });
    let body = json!({ "version": 6, "set": { "parameters.N.value": 6 }, "sources": sources });
    let q = a.ok("propose", &body);
    let said = q["proposal"]["warnings"].to_string();
    assert!(said.contains("Không ghi lời khai nguồn của D"), "{said}");
    let now = a.ok("apply", &apply(&q));
    assert_eq!(source(&now, "D"), &of);

    // A whole model the page brings is not typed, it is brought.
    let mut model = stand();
    model["parameters"]["ring"]["value"] = json!(30);
    let body = json!({ "version": 7, "model": model });
    let q = json_of(&person.send(&a.id, "propose", &body));
    assert_eq!(known(&q["proposal"]), names(&[]));
}

#[test]
fn a_source_that_shows_nothing_or_is_of_no_parameter_is_refused_with_what_to_do() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(&s, &dir, json!({}));
    let was = a.read();
    let long = "ư".repeat(201);
    let page = json!({ "kind": "page", "version": 1, "at": "2026-12-26T08:00:00Z" });
    let cases = [
        ("parameters.none", by_user("có nói"), "no_such_parameter"),
        ("parameters.D.value", by_user("có nói"), "no_such_parameter"),
        ("parts.bracket", by_user("có nói"), "no_such_parameter"),
        ("D", by_user("có nói"), "no_such_parameter"),
        ("parameters.D", json!({ "by": "user" }), "evidence_required"),
        ("parameters.D", by_user(" \n\t "), "evidence_required"),
        ("parameters.D", by_user(&long), "evidence_too_long"),
        (
            "parameters.D",
            json!({ "by": "unknown", "evidence": "?" }),
            "bad_source",
        ),
        (
            "parameters.D",
            json!({ "evidence": "có nói" }),
            "bad_source",
        ),
        ("parameters.D", json!("user"), "bad_source"),
        // What the server sees for itself nobody tells it.
        (
            "parameters.D",
            json!({ "by": "user", "evidence": page }),
            "bad_source",
        ),
        (
            "parameters.D",
            json!({ "by": "user", "evidence": "có nói", "kind": "page" }),
            "bad_source",
        ),
    ];
    let mut all = serde_json::Map::new();
    for (path, said, code) in cases {
        let sources = json!({ path: said });
        let set = json!({ "parameters.D.value": 22 });
        let propose = json!({ "version": 1, "set": set, "sources": sources });
        let create = json!({ "name": "Khác", "model": stand(), "sources": sources });
        for got in [
            a.post("propose", &propose),
            s.program("mcp:thử", "1", "POST", "models", &create),
            s.post(&format!("/api/models/{}/propose", a.id), &propose),
        ] {
            assert_eq!(
                (got.status, got.code().as_str()),
                (422, "invalid_sources"),
                "{path} {said}"
            );
            let e = got.json()["error"].clone();
            let one = &e["problems"][0];
            assert_eq!(one["code"], code, "{path} {said}");
            assert_eq!(one["path"], format!("sources.{path}"));
            let message = e["message"].as_str().expect("words");
            for k in ["reason", "remedy"] {
                let words = one[k].as_str().filter(|w| !w.is_empty()).expect(k);
                assert!(message.contains(words), "{message}");
            }
        }
        all.insert(path.into(), said);
    }
    // All of it is told at once.
    let body = json!({ "version": 1, "sources": all });
    let got = a.post("propose", &body).json();
    let told = got["error"]["problems"].as_array().expect("a list").len();
    assert_eq!(told, all.len());
    // A parameter that the same change takes away has no value to say anything of, one it brings has.
    let set = json!({ "parameters.gone": { "kind": "length", "value": 3 } });
    let sources = json!({ "parameters.gone": by_user("thêm cho tôi") });
    let q = a.ok(
        "propose",
        &json!({ "version": 1, "set": set, "sources": sources }),
    );
    assert_eq!(known(&q["proposal"]), names(&["gone"]));
    assert!(a.read() == was, "it wrote something");
    // The longest there may be is 200 characters, however many bytes.
    let sources = json!({ "parameters.D": by_user(&"ư".repeat(200)) });
    a.change(json!({}), sources);
}

#[test]
fn a_source_alone_is_no_new_design_and_yet_asks_for_a_new_yes() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(&s, &dir, json!({}));
    let now = s.approve(&a.id, None);
    let (version, hash) = (now["version"].clone(), now["contentHash"].clone());
    let person = Person::at(s.port);
    let sheet = person.look(&a.id, None);
    assert_eq!(known(&sheet), names(&[]));
    let now = a.change(json!({}), json!({ "parameters.D": by_user("lời nói") }));
    assert_eq!(now["contentHash"], hash);
    assert_eq!(now["version"], version.as_u64().expect("one") + 1);
    assert_eq!(now["designVersion"], 1);
    // The person was shown that nobody knows where the figure came from.
    let approval = &now["approval"];
    assert_eq!(
        (&approval["state"], &approval["reason"]),
        (&json!("stale"), &json!("sourcesChanged"))
    );
    let body = json!({ "version": now["version"], "name": "Mốc", "contentHash": hash });
    let got = a.post("revisions", &body);
    assert_eq!(
        (got.status, got.code().as_str()),
        (409, "stale_approval"),
        "{}",
        text(&got)
    );
    assert!(text(&got).contains("Nguồn của số liệu"), "{}", text(&got));
    let what = now["log"].as_array().and_then(|l| l.last()).expect("told");
    assert_eq!(what["what"], "Khai nguồn của D");
    assert_eq!(
        now["undo"],
        json!([]),
        "there is no other model to go back to"
    );
    assert_eq!(known(&person.look(&a.id, None)), names(&["D"]));

    // The same again is no change; other words are.
    let again =
        json!({ "version": now["version"], "sources": { "parameters.D": by_user("lời nói") } });
    let got = a.post("propose", &again);
    assert_eq!((got.status, got.code().as_str()), (422, "noChange"));

    // One that is still open is of the version before: its yes is refused like any that is old.
    let q = a.change(json!({ "parameters.D.value": 21 }), json!({}));
    assert_eq!(q["approval"]["state"], "stale");
    let open = person.look(&a.id, None);
    a.change(
        json!({}),
        json!({ "parameters.D": by_user("21 cũng được") }),
    );
    let said = person.press(&open);
    assert_eq!(
        (said.status, &json_of(&said)["error"]["code"]),
        (409, &json!("conflict"))
    );
    let sheet = person.look(&a.id, None);
    assert_eq!(source(&sheet, "D")["evidence"]["words"], "21 cũng được");
    assert_eq!(person.press(&sheet).status, 200);

    // A revision keeps what was known when it was saved, and what goes on from it takes that.
    let now = a.open();
    let body =
        json!({ "version": now["version"], "name": "Một", "contentHash": now["contentHash"] });
    a.ok("revisions", &body);
    let now = a.change(
        json!({ "parameters.D.value": 25, "parameters.N.value": 6 }),
        json!({}),
    );
    assert_eq!(known(&now), names(&[]));
    let look = a.ok("evaluate", &json!({ "revision": "R1" }));
    assert_eq!(known(&look), names(&["D"]));
    assert_eq!(known(&person.look(&a.id, Some("R1"))), names(&["D"]));
    let back =
        json!({ "version": now["version"], "from": "R1", "set": { "parameters.N.value": 8 } });
    let q = json_of(&person.send(&a.id, "propose", &back));
    let now = json_of(&person.send(&a.id, "apply", &apply(&q)));
    assert_eq!(source(&now, "D"), source(&look, "D"));
    assert_eq!(source(&now, "N")["evidence"]["kind"], "page");
    assert_eq!(known(&now), names(&["D", "N"]));
}

#[test]
fn a_file_brought_in_says_nothing_of_who_gave_its_figures() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(
        &s,
        &dir,
        json!({ "sources": { "parameters.D": by_user("lời nói") } }),
    );
    let now = s.approve(&a.id, None);
    let body =
        json!({ "version": now["version"], "name": "Một", "contentHash": now["contentHash"] });
    a.ok("revisions", &body);
    a.change(
        json!({ "parameters.x.value": -5 }),
        json!({ "parameters.x": by_user("dịch sang") }),
    );
    a.change(json!({ "parameters.x.value": -4 }), json!({}));
    a.ok("step", &json!({ "version": a.version() }));
    let file = s.get(&format!("/api/models/{}/file", a.id)).json();
    for at in [
        "/sources",
        "/revisions/0/sources",
        "/undo/0/sources",
        "/redo/0/sources",
    ] {
        assert!(file.pointer(at).is_some(), "{at}: {file}");
    }
    let got = s.post("/api/models/import", &file);
    assert_eq!(got.status, 201, "{}", text(&got));
    let new = On::at(&s, &dir, got.json()["id"].as_str().expect("an id"));
    assert_eq!(known(&new.open()), names(&[]));
    let kept = String::from_utf8(new.read()).expect("text");
    assert!(!kept.contains("sources"), "{kept}");
}

#[test]
fn what_is_known_and_what_is_put_forward_outlive_the_program() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(
        &s,
        &dir,
        json!({ "sources": { "parameters.D": by_user("lời nói") } }),
    );
    let set = json!({ "parameters.x.value": -5 });
    let sources = json!({ "parameters.x": by_user("dịch sang") });
    let told = a.ok(
        "propose",
        &json!({ "version": 1, "set": set, "sources": sources }),
    );
    let person = Person::at(s.port);
    let typed = json!({ "version": 1, "set": { "parameters.y.value": 4 } });
    let typed = json_of(&person.send(&a.id, "propose", &typed));
    let (id, file, was) = (a.id.clone(), a.file.clone(), a.read());
    drop(s);

    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    assert_eq!(known(&a.open()), names(&["D"]));
    assert!(a.read() == was);
    // This run knows no session of the one before. What a page applies without one is made, and
    // nobody can say any more that it was typed.
    let old = Person::at(s.port);
    let first = a.read();
    let q = a.ok("evaluate", &json!({ "proposal": typed["proposal"]["id"] }));
    assert_eq!(source(&q, "y")["evidence"]["kind"], "page");
    let said = old.send(&a.id, "apply", &apply(&typed));
    assert_eq!(said.status, 200);
    assert_eq!(known(&json_of(&said)), names(&["D"]));
    // The other was made from the version before.
    let got = a.post("apply", &apply(&told));
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    drop(s);

    // With the file as it was it can be applied, once, also by a program of the next run.
    fs::write(&file, &first).expect("written");
    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    let now = a.ok("apply", &apply(&told));
    assert_eq!(
        (&now["version"], known(&now)),
        (&json!(2), names(&["D", "x"]))
    );
    assert_eq!(a.ok("apply", &apply(&told))["applied"]["already"], true);
    assert_eq!(a.version(), 2);
    drop(s);

    // The same version, the same model, and somebody else's word in the file: what was put forward
    // from the other is not applied to it.
    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    let q = a.ok(
        "propose",
        &json!({ "version": 2, "set": { "parameters.N.value": 6 } }),
    );
    let mut other = a.stored();
    other["sources"]["D"]["by"] = json!("agent");
    drop(s);
    fs::write(&file, other.to_string()).expect("written");
    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    let got = a.post("apply", &apply(&q));
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    assert!(a.read() == other.to_string().into_bytes());
}

#[test]
fn a_file_changed_under_a_write_is_left_as_it_is_with_its_sources() {
    let dir = Dir::new();
    let disk = Meddler::default();
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
    let a = On::new(
        &s,
        &dir,
        json!({ "sources": { "parameters.D": by_user("lời nói") } }),
    );
    let set = json!({ "parameters.x.value": -5 });
    let sources = json!({ "parameters.x": by_user("dịch sang") });
    let body = json!({ "version": 1, "set": set, "sources": sources });
    let q = a.ok("propose", &body);
    let mut theirs = a.stored();
    theirs["sources"]["D"]["words"] = json!("lời của tệp khác");
    let theirs = theirs.to_string().into_bytes();
    let bytes = theirs.clone();
    disk.next(move |path| put_in_place(path, &bytes));
    let got = a.post("apply", &apply(&q));
    assert_eq!((got.status, got.code().as_str()), (409, "changed_outside"));
    assert!(!disk.waits());
    assert!(a.read() == theirs, "what the other wrote is gone");
    // It is read as any change from outside is, and the change that was refused is not made after all.
    let now = a.open();
    assert_eq!(source(&now, "D")["evidence"]["words"], "lời của tệp khác");
    let last = now["log"].as_array().and_then(|l| l.last()).expect("told");
    assert_eq!(
        (&now["version"], &last["by"]),
        (&json!(2), &json!("outside"))
    );
    assert_eq!(known(&now), names(&["D"]));
    assert_eq!(now["draft"]["model"]["parameters"]["x"]["value"], -6);
    let got = a.post("apply", &apply(&q));
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
}

/// A source is of the very value it was noted of: one that another program put in its place in the
/// file, and knew nothing of sources, is not the user's.
#[test]
fn a_figure_that_was_changed_in_the_file_is_of_nobody_known() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let sources = json!({ "parameters.D": by_user("lời nói"), "parameters.N": by_user("năm lỗ") });
    let a = On::new(&s, &dir, json!({ "sources": sources }));
    let person = Person::at(s.port);
    let body = json!({ "version": 1, "set": { "parameters.x.value": -5 } });
    let q = json_of(&person.send(&a.id, "propose", &body));
    let now = json_of(&person.send(&a.id, "apply", &apply(&q)));
    assert_eq!(known(&now), names(&["D", "N", "x"]));
    let now = s.approve(&a.id, None);
    let body =
        json!({ "version": now["version"], "name": "Một", "contentHash": now["contentHash"] });
    a.ok("revisions", &body);

    let mut theirs = a.stored();
    for (id, v) in [("D", 30.0), ("x", 7.0)] {
        theirs["model"]["parameters"][id]["value"] = json!(v);
    }
    theirs["undo"][0]["model"]["parameters"]["N"]["value"] = json!(6);
    let theirs = theirs.to_string().into_bytes();
    fs::write(&a.file, &theirs).expect("written");
    assert_eq!(known(&a.open()), names(&["N"]));
    assert_eq!(known(&person.look(&a.id, None)), names(&["N"]));
    let look = a.ok("evaluate", &json!({ "revision": "R1" }));
    assert_eq!(known(&look), names(&["D", "N", "x"]));
    let back = a.ok("step", &json!({ "version": a.version() }));
    assert_eq!(known(&back), names(&["D"]));

    // The same where it was done while no workbench was open.
    let (id, file) = (a.id.clone(), a.file.clone());
    drop(s);
    fs::write(&file, &theirs).expect("written");
    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    assert_eq!(known(&a.open()), names(&["N"]));
}

/// A file as the programs before this one wrote it.
#[test]
fn an_old_file_opens_and_is_not_written_by_being_read() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(&s, &dir, json!({}));
    a.change(json!({ "parameters.D.value": 22 }), json!({}));
    let now = s.approve(&a.id, None);
    let body =
        json!({ "version": now["version"], "name": "Một", "contentHash": now["contentHash"] });
    a.ok("revisions", &body);
    a.change(json!({ "parameters.D.value": 23 }), json!({}));
    let was = a.read();
    // Every field there is was there before.
    let fields: Vec<String> = a
        .stored()
        .as_object()
        .expect("one")
        .keys()
        .cloned()
        .collect();
    let known_then = [
        "id",
        "version",
        "savedAt",
        "name",
        "model",
        "parent",
        "note",
        "locks",
        "designVersion",
        "approval",
        "revisions",
        "undo",
        "redo",
        "exports",
        "log",
    ];
    assert!(
        fields.iter().all(|f| known_then.contains(&f.as_str())),
        "{fields:?}"
    );
    let id = a.id.clone();
    drop(s);
    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    assert_eq!(known(&a.open()), names(&[]));
    a.ok("evaluate", &json!({ "revision": "R1" }));
    a.ok("compare", &json!({ "from": "R1" }));
    let sources = json!({ "parameters.D": by_user("lời nói") });
    a.ok(
        "propose",
        &json!({ "version": a.version(), "sources": sources }),
    );
    Person::at(s.port).look(&a.id, None);
    assert!(a.read() == was, "it was written by being read");
}

#[test]
fn a_folder_that_is_open_takes_no_second_workbench() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(
        &s,
        &dir,
        json!({ "sources": { "parameters.D": by_user("lời nói") } }),
    );
    let was = a.read();
    let second = plate_studio::store::Store::open(&dir.0, Box::new(plate_studio::store::RealDisk));
    assert!(second.is_err());
    assert!(a.read() == was);
    assert_eq!(known(&a.open()), names(&["D"]));
}

#[test]
fn a_yes_is_of_the_sources_it_was_shown_too() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(
        &s,
        &dir,
        json!({ "sources": { "parameters.D": by_user("tin nhắn đầu") } }),
    );
    s.approve(&a.id, None);
    assert_eq!(a.open()["approval"]["state"], "approved");
    // The same figure, said to come from elsewhere.
    let set = json!({ "parameters.D.value": 20 });
    let said = json!({ "parameters.D": { "by": "agent", "evidence": "tự đoán" } });
    let body = json!({ "version": a.version(), "set": set, "sources": said });
    let q = a.ok("propose", &body);
    a.ok("apply", &apply(&q));
    let now = a.open();
    assert_eq!(source(&now, "D")["by"], "agent");
    assert_eq!(now["approval"]["state"], "stale", "{}", now["approval"]);
}

#[test]
fn the_last_file_of_the_form_before_is_kept_and_can_be_put_back() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(
        &s,
        &dir,
        json!({ "sources": { "parameters.D": by_user("lời nói") } }),
    );
    let aside = dir.0.join("backup").join("models");
    let kept = || -> Vec<PathBuf> {
        let all = fs::read_dir(&aside).into_iter().flatten().flatten();
        all.map(|e| e.path()).collect()
    };
    a.change(json!({ "parameters.D.value": 21 }), json!({}));
    assert!(kept().is_empty(), "nothing went to another form");
    // The first yes that goes with the sources is one a program of round 9 cannot read.
    let was = a.read();
    let version = a.version();
    s.approve(&a.id, None);
    let all = kept();
    assert_eq!(all.len(), 1);
    let one = &all[0];
    let name = one.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with(&format!("{}.v{version}-", a.id)), "{name}");
    assert!(fs::read(one).expect("read") == was, "another file is kept");
    assert!(
        String::from_utf8(a.read())
            .unwrap()
            .contains("sourcesSha256")
    );
    // Of what comes after nothing more is kept aside: it is of the same form.
    a.change(json!({ "parameters.D.value": 22 }), json!({}));
    s.approve(&a.id, None);
    assert_eq!(kept().len(), 1);

    // In a copy of the folder the file goes back to its place, and all is as it was then.
    let other = Dir::new();
    let models = other.0.join("models");
    fs::create_dir_all(&models).expect("made");
    let back = models.join(format!("{}.json", a.id));
    fs::copy(one, &back).expect("copied");
    let t = Running::plain(&other);
    let b = On::at(&t, &other, &a.id);
    let now = b.open();
    assert_eq!(now["version"], version);
    assert_eq!(now["approval"]["state"], "pending");
    assert!(b.read() == was, "it was written by being read");
}

#[test]
fn where_the_file_before_cannot_be_kept_nothing_goes_over_it() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(&s, &dir, json!({}));
    // A file where the folder is to be.
    fs::write(dir.0.join("backup"), "không phải thư mục").expect("written");
    let was = a.read();
    let person = Person::at(s.port);
    let sheet = person.look(&a.id, None);
    let said = person.press(&sheet);
    assert!(said.status >= 500, "{}", said.status);
    assert!(a.read() == was, "it was written over without a copy");
}
