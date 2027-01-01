//! The examples of a contract in docs, held to what the programs answer: each call there is made
//! again, in the same order, and has to be answered with the same JSON. Only ids, times, addresses,
//! checksums of packages and milliseconds differ, and those are masked.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::Agent;

/// A file of docs, read.
pub fn told(name: &str) -> Value {
    let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/");
    let text = std::fs::read_to_string(format!("{at}{name}")).expect("the contract");
    serde_json::from_str(&text).expect("JSON")
}

/// The codes of a table of the contract.
pub fn codes(v: &Value) -> BTreeSet<String> {
    v.as_object().expect("codes").keys().cloned().collect()
}

/// Those of a table of the program.
pub fn due(all: &[(&str, &str)]) -> BTreeSet<String> {
    all.iter().map(|c| c.0.to_string()).collect()
}

pub const PROJECT: &str = "a-0000000000000000";
pub const PROPOSAL: &str = "q-0000000000000000";
pub const SCAN: &str = "s-0000000000000000";
pub const TIME: &str = "2026-12-26T08:00:00Z";
pub const SUM: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Whether `s` is an id that was made up on the way: a letter and sixteen hexadecimal digits.
fn named(s: &str, letter: char) -> bool {
    let rest = s.strip_prefix(letter).and_then(|s| s.strip_prefix('-'));
    rest.is_some_and(|r| r.len() == 16 && r.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// `v` with what differs from run to run put to the same.
pub struct Mask {
    /// What is written out in every string, and what stands for it.
    pub words: Vec<(String, &'static str)>,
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
            Value::String(s) if named(s, 's') => json!(SCAN),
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
                        "sha256" | "packageSha256" | "reportSha256" => json!(SUM),
                        // Of an approval it is a code. Beside who gave a figure it is told as it is.
                        "evidence" if v.is_string() && !o.contains_key("by") => json!(SUM),
                        "bytes" | "milliseconds" => json!(1),
                        // How long a scan took, and how much there was to do in it.
                        "seconds" if o.contains_key("progress") => json!(1),
                        "intervals" | "nodeVisits" | "kernelCalls"
                            if o.contains_key("ranOutOfTime") =>
                        {
                            json!(1)
                        }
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

/// The same all the way down, a number to nine digits: the last ones differ between machines. What
/// was told stays; a field that came since is one of `since`, by its name.
pub fn same(at: &str, told: &Value, real: &Value, since: &[&str]) {
    match (told, real) {
        (Value::Object(t), Value::Object(r)) => {
            let names = |o: &Map<String, Value>| o.keys().cloned().collect::<BTreeSet<_>>();
            let mut now = names(r);
            now.retain(|k| t.contains_key(k) || !since.contains(&k.as_str()));
            assert_eq!(names(t), now, "{at}");
            for (k, v) in t {
                // What to do next is said in words, which may get better. The rest is held to.
                if k == "next" && since.contains(&"next") && r[k].is_string() {
                    continue;
                }
                same(&format!("{at}.{k}"), v, &r[k], since);
            }
        }
        (Value::Array(t), Value::Array(r)) => {
            // A file that came since is one of `since` as well, by its path.
            let new = |v: &Value| {
                let path = v["path"].as_str().unwrap_or_default();
                since.contains(&path) && !t.iter().any(|t| t["path"] == path)
            };
            let r: Vec<&Value> = r.iter().filter(|v| !new(v)).collect();
            assert_eq!(t.len(), r.len(), "{at}");
            for (k, (t, r)) in t.iter().zip(r).enumerate() {
                same(&format!("{at}[{k}]"), t, r, since);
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
pub struct Record<'a> {
    pub a: &'a Agent,
    pub mask: Mask,
    pub all: Vec<Value>,
}

impl Record<'_> {
    pub fn keep(&mut self, name: &str, tool: &str, arguments: &Value, what: &str, answer: &Value) {
        let mut one = json!({ "name": name, "tool": tool, "arguments": self.mask.of(arguments) });
        one[what] = self.mask.of(answer);
        self.all.push(one);
    }

    pub async fn call(&mut self, name: &str, tool: &str, arguments: Value) -> Value {
        let got = self.a.call(tool, arguments.clone()).await.value;
        if let Some(id) = got["project"].as_str()
            && self.mask.words.iter().all(|w| w.0 != id)
        {
            self.mask.words.push((id.into(), PROJECT));
        }
        self.keep(name, tool, &arguments, "answer", &got);
        got
    }

    pub async fn refused(&mut self, name: &str, tool: &str, arguments: Value) -> Value {
        let got = self.a.refused(tool, arguments.clone()).await;
        self.keep(name, tool, &arguments, "error", &got);
        got
    }
}
