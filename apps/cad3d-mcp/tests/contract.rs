//! What is told to Mạch Lab in docs/round7-contract.json, held to what the programs answer: every
//! example there against the same thing asked of them. Codes and times differ; which fields there
//! are, of what kind, and the words that have a meaning do not.

mod common;

use common::{Agent, Dir, json_of, page, person};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn told() -> Value {
    let at = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/round7-contract.json"
    );
    let text = std::fs::read_to_string(at).expect("the contract");
    serde_json::from_str(&text).expect("JSON")
}

fn keys(v: &Value) -> BTreeSet<&str> {
    let all = v.as_object().expect("an object");
    all.keys().map(String::as_str).collect()
}

/// Holds `real` to `example`: the same fields, each of the same kind, all the way down.
fn same_shape(at: &str, example: &Value, real: &Value) {
    match (example, real) {
        (Value::Object(_), Value::Object(_)) => {
            assert_eq!(keys(example), keys(real), "{at}");
            for (k, v) in example.as_object().expect("an object") {
                same_shape(&format!("{at}.{k}"), v, &real[k]);
            }
        }
        (Value::Array(e), Value::Array(r)) => {
            for (e, r) in e.iter().zip(r) {
                same_shape(&format!("{at}[]"), e, r);
            }
        }
        (Value::String(_), Value::String(_))
        | (Value::Number(_), Value::Number(_))
        | (Value::Bool(_), Value::Bool(_)) => {}
        _ => panic!("{at} is {real}, the contract has {example}"),
    }
}

/// The part of an answer that the contract speaks of, by the fields of `example`.
fn part(example: &Value, real: &Value) -> Value {
    let named = keys(example).into_iter();
    named.map(|k| (k.to_string(), real[k].clone())).collect()
}

/// The head of a picture, which is what is read of it, in base64: 800 × 600 of PNG.
const PICTURE: &str = "iVBORw0KGgoAAAANSUhEUgAAAyAAAAJYCAIAAAAAAAAA";

#[tokio::test(flavor = "multi_thread")]
async fn what_mach_lab_is_told_is_what_it_gets() {
    let c = told();
    let dir = Dir::new();
    let a = Agent::start(&dir, "claude-code").await;
    let port = a.port().await;

    let can = a.call("cad_capabilities", Value::Null).await.value;
    assert_eq!(can["contract"], c["capabilities"]["example"]);
    let meta = json_of(&page(port, "GET", "/api/meta", Value::Null));
    assert_eq!(meta["contract"], can["contract"]);
    // Programs that were handed over in round 7 may be open when a newer one takes over their
    // folder. They ask only a workbench that answers this.
    assert_eq!(meta["api"], 7);
    let api = meta["api"].to_string();
    let says = c["migration"]["httpApi"].as_str().expect("words");
    assert!(says.contains(&format!("answers api {api}.")), "{api}");

    // The plate of the example: twelve figures of thirteen are given.
    let example = &c["cad_open"]["example"];
    let mut set = example["figures"].clone();
    let paths: BTreeSet<&str> = c["figures"]["paths"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(keys(&set), paths);
    set.as_object_mut().expect("an object").remove("a.pitchY");
    let made = a
        .call(
            "cad_create_plate",
            json!({ "name": "Hợp đồng", "set": set }),
        )
        .await
        .value;
    let id = made["project"].as_str().expect("an id").to_string();
    for path in &paths {
        let (want, is) = (&example["figures"][path], &made["figures"][path]);
        assert_eq!(want.as_f64(), is.as_f64(), "{path}");
    }
    assert_eq!(made["fieldOrigins"], example["fieldOrigins"]);
    assert_eq!(made["source"], c["source"]["kinds"][0]);

    let save = |v: &Value| {
        let (version, hash) = (&v["version"], &v["contentHash"]);
        json!({ "project": id, "version": version, "contentHash": hash, "name": "Bản đầu" })
    };
    let no = &c["errors"]["examples"];
    let e = a.refused("cad_save_revision", save(&made)).await;
    assert_eq!(e["code"], "approval_required", "{e}");
    same_shape("approval_required", &no["approval_required"], &e);
    for k in [
        "code",
        "status",
        "message",
        "of",
        "state",
        "reason",
        "toConfirm",
    ] {
        assert_eq!(e[k], no["approval_required"][k], "{k}");
    }

    // A drawing is linked as the page and Mạch Lab do it, by its bytes.
    let link = |body: Value| page(port, "PUT", &format!("/api/projects/{id}/source"), body);
    let said = link(json!({ "version": made["version"], "image": PICTURE }));
    assert_eq!(said.status, 200, "{}", json_of(&said));
    let p = a.call("cad_open", json!({ "project": id })).await.value;
    same_shape("source", &c["source"]["kinds"][1], &p["source"]);
    let bad = link(json!({ "version": p["version"], "image": "bm8gcGljdHVyZQ==" }));
    let late = link(json!({ "version": 1, "manual": true }));
    for (said, code) in [(bad, "badImage"), (late, "conflict")] {
        let status = said.status.to_string();
        assert_eq!(c["source"]["link"]["refusals"][&status], code);
        assert_eq!(json_of(&said)["error"]["code"], code);
    }

    let ok = a.approved(&id, None).await;
    let one = a.call("cad_save_revision", save(&ok)).await.value;
    let v = &one["version"];
    let set = json!({ "plate.thickness": 8 });
    let args = json!({ "project": id, "version": v, "set": set, "unlock": ["thickness"] });
    let x = a.call("cad_propose", args).await.value;
    let args = json!({ "project": id, "proposal": x["proposal"], "version": x["baseVersion"] });
    a.call("cad_apply", args).await;
    let now = a.call("cad_open", json!({ "project": id })).await.value;
    let (here, r1) = (part(example, &now), &example["revisions"][0]);
    let mut here = here;
    here["revisions"] = json!([part(r1, &now["revisions"][0])]);
    same_shape("cad_open", example, &here);
    let (want, is) = (&example["approval"], &now["approval"]);
    assert_eq!(
        (&is["state"], &is["reason"]),
        (&want["state"], &want["reason"])
    );
    assert_eq!(is["toConfirm"], want["toConfirm"]);
    assert_eq!(
        now["revisions"][0]["approval"]["state"],
        r1["approval"]["state"]
    );
    let at = format!("http://127.0.0.1:{port}/approve.html#project={id}");
    assert_eq!(is["page"], at);
    let of = format!("{at}&revision=R1");
    assert_eq!(now["revisions"][0]["approval"]["page"], of);

    let e = a.refused("cad_save_revision", save(&now)).await;
    same_shape("stale_approval", &no["stale_approval"], &e);
    for k in ["code", "status", "message", "of", "state", "reason"] {
        assert_eq!(e[k], no["stale_approval"][k], "{k}");
    }
    // Under the name of R1 it would be the save of R1 once more, and answered as done.
    let mut old = save(&made);
    old["name"] = json!("Bản khác");
    let mut e = a.refused("cad_save_revision", old).await;
    let key = e["last"].as_object_mut().expect("a change").remove("key");
    assert_eq!(key.as_ref(), Some(&x["proposal"]));
    same_shape("conflict", &no["conflict"], &e);
    assert_eq!(e["message"], no["conflict"]["message"]);
    let list = a.call("cad_list_projects", Value::Null).await.value;
    assert_eq!(list["projects"][0]["approval"], "stale");

    // The record that goes with R1, in the answer and in the package.
    let hash = &now["revisions"][0]["contentHash"];
    let args = json!({ "project": id, "revision": "R1", "contentHash": hash });
    let packed = a.call("cad_export_verified", args).await.value;
    let record = &packed["approval"];
    same_shape("package", &c["package"]["example"], record);
    for k in ["schema", "meaning", "revision", "fieldOrigins"] {
        assert_eq!(record[k], c["package"]["example"][k], "{k}");
    }
    assert_eq!(record["confirmed"], json!({ "a.pitchY": 60.0 }));
    let file = packed["artifact"]["file"].as_str().expect("a path");
    let file = std::fs::File::open(file).expect("the package");
    let mut zip = zip::ZipArchive::new(file).expect("a ZIP");
    let manifest: Value = zip
        .by_name("manifest.json")
        .map(|f| serde_json::from_reader(f).expect("JSON"))
        .expect("a manifest");
    assert_eq!(manifest["approval"], *record);

    // The page of approval has what a test of Mạch Lab's would look for.
    let html = page(port, "GET", "/approve.html", Value::Null);
    let html = String::from_utf8(html.body).expect("text");
    let script = page(port, "GET", "/approve.js", Value::Null);
    let script = String::from_utf8(script.body).expect("text");
    for (what, selector) in c["page"]["selectors"].as_object().expect("an object") {
        let selector = selector.as_str().expect("a selector");
        let there = match selector.split_once("[data-") {
            Some((_, more)) if !selector.starts_with('#') => {
                let name = more.split('=').next().expect("a name");
                script.contains(&format!("'data-{name}'"))
            }
            _ => {
                let id = selector[1..].split('[').next().expect("an id");
                html.contains(&format!("id=\"{id}\""))
            }
        };
        assert!(there, "{what}: {selector}");
    }
    // What the page itself may be told, each once.
    let who = person::Person::at(port);
    let sheet = who.look(&id, None);
    let yes = |ticket: &Value| json!({ "ticket": ticket, "confirmed": {}, "manual": false });
    let unknown = who.send(&id, "approval", &yes(&json!("x")));
    let outside = page(
        port,
        "POST",
        &format!("/api/projects/{id}/approval"),
        yes(&sheet["ticket"]),
    );
    for (said, code) in [(unknown, "ticketSpent"), (outside, "notThePage")] {
        let words = c["errors"]["ofThePage"][code].as_str().expect("words");
        assert!(words.starts_with(&said.status.to_string()), "{code}");
        assert_eq!(json_of(&said)["error"]["code"], code);
    }
    a.stop().await;
}
