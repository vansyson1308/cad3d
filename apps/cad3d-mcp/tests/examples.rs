//! The calls written out in the guide are made as they stand there, one after the other.

mod common;

use common::{Agent, Dir};
use serde_json::{Value, json};

const GUIDE: &str = include_str!("../docs/tu-ban-ve-den-ho-so.md");

/// The calls of the guide: the tool, the code of the refusal it is to meet, and its arguments.
fn calls() -> Vec<(&'static str, Option<&'static str>, &'static str)> {
    let mut all = Vec::new();
    for block in GUIDE.split("```json ").skip(1) {
        let (head, rest) = block.split_once('\n').expect("a line");
        let (args, _) = rest.split_once("```").expect("it is closed");
        let mut words = head.split_whitespace();
        all.push((words.next().expect("a tool"), words.next(), args));
    }
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn the_calls_of_the_guide_do_what_it_says() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-reader").await;
    let mut known =
        json!({ "project": null, "version": null, "contentHash": null, "proposal": null });
    let mut done = Vec::new();
    for (tool, refusal, args) in calls() {
        let mut text = args.to_string();
        for (name, key) in [
            ("PROJECT", "project"),
            ("VERSION", "version"),
            ("CONTENT_HASH", "contentHash"),
            ("PROPOSAL", "proposal"),
        ] {
            let v = &known[key];
            let v = v.as_str().map_or_else(|| v.to_string(), str::to_string);
            text = text.replace(name, &v);
        }
        let args: Value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{tool}: {e}: {text}"));
        if let Some(code) = refusal {
            let e = a.refused(tool, args).await;
            assert_eq!(e["code"], code, "{tool}");
            // Where the guide sends the user to the page, a person goes there.
            if e["page"].is_string() {
                let id = known["project"].as_str().expect("an id");
                a.approved(id, None).await;
            }
            continue;
        }
        let got = a.call(tool, args).await.value;
        match tool {
            // A proposal stores nothing: what is known of the project stays.
            "cad_propose" => {
                assert_eq!(got["stored"], false);
                known["proposal"] = got["proposal"].clone();
            }
            "cad_create_plate" => {
                assert_eq!(got["startingValues"], json!({}));
                assert_eq!(got["status"], "meetsRules");
            }
            "cad_compare" => {
                assert_eq!(
                    got["changes"]["unchangedHoles"].as_array().map(Vec::len),
                    Some(8)
                );
                assert_eq!(
                    got["changes"]["changedFigures"].as_array().map(Vec::len),
                    Some(1)
                );
            }
            "cad_export_verified" => {
                assert_eq!(got["verified"], true);
                assert_eq!(got["approval"]["revision"], got["revision"]["id"]);
            }
            _ => {}
        }
        if got["project"].is_string() && got["version"].is_u64() && tool != "cad_propose" {
            for key in ["project", "version"] {
                known[key] = got[key].clone();
            }
            if got["contentHash"].is_string() {
                known["contentHash"] = got["contentHash"].clone();
            }
        }
        done.push(tool);
    }
    for tool in [
        "cad_capabilities",
        "cad_list_projects",
        "cad_open",
        "cad_create_plate",
        "cad_propose",
        "cad_preview",
        "cad_evaluate",
        "cad_compare",
        "cad_apply",
        "cad_save_revision",
        "cad_export_verified",
    ] {
        assert!(done.contains(&tool), "the guide shows no call of {tool}");
    }
    // The last proposal of the guide names the holes that run into each other.
    let of = json!({ "project": known["project"], "proposal": known["proposal"] });
    let e = a.call("cad_evaluate", of).await.value;
    assert_eq!(e["status"], "noShape");
    let findings = e["evaluation"]["findings"].as_array().expect("findings");
    let first = findings.iter().find(|f| f["severity"] == "geometry");
    assert_eq!(first.expect("one")["holes"], json!(["A.NE", "B.NE"]));
    a.stop().await;
}
