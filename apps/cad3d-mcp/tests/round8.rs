//! What is told to Mạch Lab in docs/round8-contract.json, held to what the programs answer: each
//! example there is asked again, in the same order, and has to be answered with the very same JSON.
//! Only ids, times, addresses, checksums of packages and milliseconds differ, and those are masked.
//!
//! With CONTRACT_OUT set to a file, the examples as they came out are written there.

mod common;

use common::contract::{Mask, Record, codes, due, same, told};
use common::{Agent, Dir};
use parametric::package::FAULTS;
use parametric::problem::CODES;
use plate_studio::model_api::limits;
use plate_studio::verdict::{self, verdict};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const CONTRACT: &str = "round8-contract.json";

/// What answers tell since then, besides. Programs were told to pass over names they do not know.
const SINCE: [&str; 6] = [
    "sourcesSha256",
    "conclusion",
    "sources.json",
    "wayWhenApproved",
    "assumptions",
    "sources",
];

#[tokio::test(flavor = "multi_thread")]
async fn every_example_is_answered_as_it_says() {
    let c = told(CONTRACT);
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
        same(t["name"].as_str().unwrap_or_default(), t, r, &SINCE);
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
    let (c, l) = (told(CONTRACT), limits());
    for k in ["schema", "units", "axes", "limits", "notChecked"] {
        assert_eq!(c[k], l[k], "{k}");
    }
    // Motion was not offered then and is now: docs/round9-contract.json tells of it.
    let mut then = c["notOffered"].clone();
    let gone = then.as_object_mut().expect("a table").remove("motion");
    assert!(gone.is_some() && l["motion"].is_object());
    assert_eq!(then, l["notOffered"]);
    // Those that came since are told there too.
    let mut all = codes(&c["codes"]["problems"]);
    all.extend(codes(&told("round9-contract.json")["codes"]["problems"]));
    all.extend(codes(&told("round10-contract.json")["codes"]["problems"]));
    assert_eq!(all, due(&CODES));
    assert_eq!(codes(&c["codes"]["package"]), due(&FAULTS));
    let mut all = codes(&c["codes"]["verify"]);
    all.extend(codes(&told("round9-contract.json")["codes"]["verify"]));
    assert_eq!(all, due(&verdict::CODES));
    assert_eq!(c["verify"]["schema"], verdict::SCHEMA);
    let says = c["httpApi"].as_str().expect("words");
    let api = plate_studio::server::API;
    assert!(says.contains(&format!("answers api {api}.")), "{api}");
}
