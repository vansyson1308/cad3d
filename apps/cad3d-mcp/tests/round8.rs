//! What is told to Mạch Lab in docs/round8-contract.json, held to what the programs answer: each
//! example there is asked again, in the same order, and has to be answered with the very same JSON.
//! Only ids, times, addresses, checksums of packages and milliseconds differ, and those are masked.
//!
//! With CONTRACT_OUT set to a file, the examples as they came out are written there.

mod common;

use std::collections::BTreeSet;
use std::path::Path;

use common::{Agent, Dir};
use parametric::package::FAULTS;
use parametric::problem::CODES;
use plate_studio::model_api::limits;
use plate_studio::verdict::{self, verdict};
use serde_json::{Map, Value, json};
use springrep::ctx::Ctx;

fn told() -> Value {
    let at = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/round8-contract.json"
    );
    let text = std::fs::read_to_string(at).expect("the contract");
    serde_json::from_str(&text).expect("JSON")
}

const PROJECT: &str = "a-0000000000000000";
const PROPOSAL: &str = "q-0000000000000000";
const TIME: &str = "2026-12-26T08:00:00Z";
const SUM: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Whether `s` is an id that was made up on the way: a letter and sixteen hexadecimal digits.
fn named(s: &str, letter: char) -> bool {
    let rest = s.strip_prefix(letter).and_then(|s| s.strip_prefix('-'));
    rest.is_some_and(|r| r.len() == 16 && r.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// `v` with what differs from run to run put to the same.
struct Mask {
    /// What is written out in every string, and what stands for it.
    words: Vec<(String, &'static str)>,
}

impl Mask {
    fn text(&self, s: &str) -> String {
        let all = self.words.iter();
        all.fold(s.to_string(), |s, (from, to)| s.replace(from, to))
    }

    fn of(&self, v: &Value) -> Value {
        match v {
            Value::String(s) if named(s, 'a') => json!(PROJECT),
            Value::String(s) if named(s, 'q') => json!(PROPOSAL),
            Value::String(s) => json!(self.text(s)),
            Value::Array(a) => a.iter().map(|v| self.of(v)).collect(),
            Value::Object(o) => {
                let one = |(k, v): (&String, &Value)| {
                    let v = match k.as_str() {
                        _ if v.is_null() => Value::Null,
                        "savedAt" | "createdAt" | "approvedAt" | "exportedAt" | "at"
                            if v.is_string() =>
                        {
                            json!(TIME)
                        }
                        "sha256" | "packageSha256" => json!(SUM),
                        // Of an approval it is a code. Beside who gave a figure it is told as it is.
                        "evidence" if !o.contains_key("by") => json!(SUM),
                        "bytes" | "milliseconds" => json!(1),
                        "largestDeviationMm" => json!(0),
                        "file" | "folder"
                            if v.as_str().is_some_and(|p| Path::new(p).is_absolute()) =>
                        {
                            json!("<a path on this machine>")
                        }
                        "source" if o.contains_key("version") => json!("<of the kernel>"),
                        _ => self.of(v),
                    };
                    (k.clone(), v)
                };
                Value::Object(o.iter().map(one).collect::<Map<_, _>>())
            }
            _ => v.clone(),
        }
    }
}

/// The same all the way down, a number to nine digits: the last ones differ between machines.
fn same(at: &str, told: &Value, real: &Value) {
    match (told, real) {
        (Value::Object(t), Value::Object(r)) => {
            let names = |o: &Map<String, Value>| o.keys().cloned().collect::<BTreeSet<_>>();
            assert_eq!(names(t), names(r), "{at}");
            for (k, v) in t {
                same(&format!("{at}.{k}"), v, &r[k]);
            }
        }
        (Value::Array(t), Value::Array(r)) => {
            assert_eq!(t.len(), r.len(), "{at}");
            for (k, (t, r)) in t.iter().zip(r).enumerate() {
                same(&format!("{at}[{k}]"), t, r);
            }
        }
        (Value::Number(t), Value::Number(r)) => {
            let (t, r) = (t.as_f64().unwrap(), r.as_f64().unwrap());
            let off = (t - r).abs();
            assert!(off <= 1e-9 * t.abs().max(1.0), "{at}: {t} {r}");
        }
        _ => assert_eq!(told, real, "{at}"),
    }
}

/// Every call that was made, as the contract shows it.
struct Record<'a> {
    a: &'a Agent,
    mask: Mask,
    all: Vec<Value>,
}

impl Record<'_> {
    fn keep(&mut self, name: &str, tool: &str, arguments: &Value, what: &str, answer: &Value) {
        let mut one = json!({ "name": name, "tool": tool, "arguments": self.mask.of(arguments) });
        one[what] = self.mask.of(answer);
        self.all.push(one);
    }

    async fn call(&mut self, name: &str, tool: &str, arguments: Value) -> Value {
        let got = self.a.call(tool, arguments.clone()).await.value;
        if let Some(id) = got["project"].as_str()
            && self.mask.words.iter().all(|w| w.0 != id)
        {
            self.mask.words.push((id.into(), PROJECT));
        }
        self.keep(name, tool, &arguments, "answer", &got);
        got
    }

    async fn refused(&mut self, name: &str, tool: &str, arguments: Value) -> Value {
        let got = self.a.refused(tool, arguments.clone()).await;
        self.keep(name, tool, &arguments, "error", &got);
        got
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_example_is_answered_as_it_says() {
    let c = told();
    let dir = Dir::new();
    let a = Agent::start(&dir, "claude-code").await;
    let at = format!("http://127.0.0.1:{}/", a.port().await);
    let mut r = Record {
        a: &a,
        mask: Mask {
            words: vec![(at, "http://127.0.0.1:41999/")],
        },
        all: Vec::new(),
    };

    let create = json!({ "name": "Đế hai chốt", "model": c["model"] });
    let made = r.call("create", "cad_create_model", create).await;
    let id = made["project"].clone();
    let mut version = made["version"].clone();
    let propose =
        |version: &Value, set: Value| json!({ "project": id, "version": version, "set": set });
    let to = json!({ "parameters.width.value": 70, "parameters.pins.value": 3, "parameters.pins.max": 6 });
    let q = r
        .call("propose", "cad_propose", propose(&version, to))
        .await;
    let other = propose(&version, json!({ "parameters.width.value": 64 }));
    let late = r.a.call("cad_propose", other).await.value;
    let apply = |q: &Value| json!({ "project": id, "proposal": q["proposal"], "version": q["baseVersion"] });
    version = r.call("apply", "cad_apply", apply(&q)).await["version"].clone();
    r.refused("conflict", "cad_apply", apply(&late)).await;

    let wrong = json!({
        "parts.base.features.holed.tools": ["ghost"],
        "parts.flag.profiles.shape.loops.edge": { "path": { "start": [0, 0], "segments": [{ "line": [20, 0] }, { "line": [20, 5] }] } },
    });
    r.refused("invalid", "cad_propose", propose(&version, wrong))
        .await;

    let into = json!({ "occurrences.flag.place.1.translate.0": 40 });
    let q = r
        .call("interference", "cad_propose", propose(&version, into))
        .await;
    let now = r.a.call("cad_apply", apply(&q)).await.value;
    let save = |name: &str, p: &Value| json!({ "project": id, "version": p["version"], "name": name, "contentHash": p["contentHash"] });
    r.refused("blocked", "cad_save_revision", save("Chạm nhau", &now))
        .await;
    let undo = json!({ "project": id, "version": now["version"] });
    let now = r.call("undo", "cad_undo", undo).await;

    r.refused(
        "approvalRequired",
        "cad_save_revision",
        save("Bản đầu", &now),
    )
    .await;
    let name = id.as_str().expect("an id");
    let now = r.a.approved(name, None).await;
    let saved = r
        .call("save", "cad_save_revision", save("Bản đầu", &now))
        .await;
    let export = json!({ "project": id, "revision": "R1", "contentHash": saved["revisions"][0]["contentHash"] });
    let pack = r.call("export", "cad_export_verified", export).await;
    let measure =
        json!({ "project": id, "revision": "R1", "pairs": [["base", "flag"], ["pin.1", "pin.2"]] });
    r.call("measure", "cad_evaluate", measure).await;

    let path = pack["artifact"]["file"].as_str().expect("a path");
    let (v, said) = verdict(
        &std::fs::read(path).expect("the package"),
        None,
        &Ctx::new(),
    );
    assert_eq!(v, verdict::Verdict::Pass);
    let args = json!(["verify", "PACKAGE.zip", "--json"]);
    r.keep("verify", "plate-studio", &args, "answer", &said);

    // Who gave a figure: a proposal is enough to see it.
    let version = r.a.call("cad_open", json!({ "project": id })).await.value["version"].clone();
    let mut sourced = propose(&version, json!({ "parameters.width.value": 64 }));
    sourced["sources"] = json!({ "parameters.width": { "by": "user", "evidence": "tin nhắn của người dùng: đế rộng 64 mm" } });
    r.call("sources", "cad_propose", sourced.clone()).await;
    sourced["sources"]["parameters.width"] = json!({ "by": "user" });
    sourced["sources"]["parameters.height"] = json!({ "by": "agent", "evidence": "tự chọn" });
    r.refused("invalidSources", "cad_propose", sourced).await;

    let all = json!(r.all);
    if let Ok(to) = std::env::var("CONTRACT_OUT") {
        std::fs::write(to, serde_json::to_string_pretty(&all).expect("JSON")).expect("written");
    }
    let told = c["examples"].as_array().expect("a list");
    for (t, r) in told.iter().zip(all.as_array().expect("a list")) {
        same(t["name"].as_str().unwrap_or_default(), t, r);
    }
    assert_eq!(told.len(), r.all.len());

    // The transform it tells of, on the point it tells: of the flag, which nothing makes its own
    // mirror image.
    let t = &c["transform"]["example"];
    let flag = made["evaluation"]["occurrences"]
        .as_array()
        .expect("a list");
    let flag = flag.iter().find(|o| o["id"] == t["occurrence"]).unwrap();
    let number = |v: &Value| v.as_f64().expect("a number");
    for k in 0..3 {
        let row = &flag["rotation"][k];
        let turned: f64 = (0..3)
            .map(|i| number(&row[i]) * number(&t["local"][i]))
            .sum();
        let got = turned + number(&flag["origin"][k]);
        assert!((got - number(&t["assembly"][k])).abs() < 1e-9, "{k}: {got}");
    }
    a.stop().await;
}

#[test]
fn its_limits_and_codes_are_those_of_the_program() {
    let (c, l) = (told(), limits());
    for k in [
        "schema",
        "units",
        "axes",
        "limits",
        "notOffered",
        "notChecked",
    ] {
        assert_eq!(c[k], l[k], "{k}");
    }
    let codes = |v: &Value| {
        v.as_object()
            .expect("codes")
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    let due = |all: &[(&str, &str)]| all.iter().map(|c| c.0.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(codes(&c["codes"]["problems"]), due(&CODES));
    assert_eq!(codes(&c["codes"]["package"]), due(&FAULTS));
    assert_eq!(codes(&c["codes"]["verify"]), due(&verdict::CODES));
    assert_eq!(c["verify"]["schema"], verdict::SCHEMA);
    let says = c["httpApi"].as_str().expect("words");
    let api = plate_studio::server::API;
    assert!(says.contains(&format!("answers api {api}.")), "{api}");
}
