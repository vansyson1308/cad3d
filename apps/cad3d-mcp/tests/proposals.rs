//! Proposals over the end of the program that made them, as an agent meets it.

mod common;

use common::{Agent, Dir, Hand};
use serde_json::{Value, json};

/// The tool that starts a project of each kind, and two values for one figure of it, with the word
/// that takes.
const KINDS: [(&str, &str, [f64; 2], &[&str]); 3] = [
    (
        "cad_create_plate",
        "plate.width",
        [180.0, 190.0],
        &["plate_size"],
    ),
    ("cad_create_lightdock", "shell.height", [30.0, 31.0], &[]),
    ("cad_create_digit", "bar.gap", [4.0, 5.0], &[]),
];

fn change(project: &Value, figure: &str, to: f64, unlock: &[&str]) -> Value {
    json!({ "project": project, "version": 1, "set": { figure: to }, "unlock": unlock })
}

fn that(p: &Value) -> Value {
    json!({ "project": p["project"], "proposal": p["proposal"], "version": p["baseVersion"] })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_outlives_the_program_that_made_it_and_still_waits_for_the_word() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "one").await;
    let mut made = Vec::new();
    for (create, figure, to, unlock) in KINDS {
        let new = a.call(create, json!({ "name": create })).await.value;
        let mut two = Vec::new();
        for to in to {
            let args = change(&new["project"], figure, to, unlock);
            two.push(a.call("cad_propose", args).await.value);
        }
        made.push(two);
    }
    a.stop().await;

    let b = Agent::start(&dir, "two").await;
    for two in &made {
        let p = &two[0];
        let project = json!({ "project": p["project"] });
        let open = b.call("cad_open", project.clone()).await.value;
        assert_eq!((&open["version"], &open["undo"]), (&json!(1), &json!([])));
        assert_eq!(open["contentHash"], p["baseContentHash"]);
        let look = json!({ "project": p["project"], "proposal": p["proposal"] });
        let seen = b.call("cad_evaluate", look).await.value;
        assert_eq!(seen["contentHash"], p["contentHash"]);
        assert_eq!(seen["outdated"], false);

        let done = b.call("cad_apply", that(p)).await.value;
        assert_eq!(done["contentHash"], p["contentHash"]);
        assert_eq!(done["applied"]["already"], false);
        let twice = b.call("cad_apply", that(p)).await.value;
        assert_eq!(twice["applied"]["already"], true);
        assert_eq!(
            (&done["version"], &twice["version"]),
            (&json!(2), &json!(2))
        );
        let e = b.refused("cad_apply", that(&two[1])).await;
        assert_eq!((&e["code"], &e["current"]), (&json!("conflict"), &json!(2)));
        assert_eq!(e["last"]["by"], "mcp:two");
        let now = b.call("cad_open", project).await.value;
        assert_eq!(now["version"], 2);
        if now["kind"] == "plate" {
            // Where the figures come from went into the file with it, and nobody said yes yet.
            assert_eq!(now["fieldOrigins"]["plate.width"], "edited");
            assert_eq!(now["fieldOrigins"]["plate.height"], "defaulted");
            let save = json!({
                "project": p["project"], "version": 2,
                "contentHash": now["contentHash"], "name": "Bản đầu",
            });
            let e = b.refused("cad_save_revision", save).await;
            assert_eq!(e["code"], "approval_required");
        }
    }
    b.stop().await;
}

/// The program that has the folder open is killed with nothing left to do but die.
#[test]
fn a_proposal_outlives_a_program_that_is_killed() {
    let dir = Dir::new();
    let (mut h, _) = Hand::start(&dir, &[]);
    let call = |h: &mut Hand, tool: &str, args: Value| {
        let r = h.tool(tool, args);
        assert_ne!(r["isError"], true, "{tool}: {r}");
        r["structuredContent"].clone()
    };
    let made = KINDS.map(|(create, figure, to, unlock)| {
        let new = call(&mut h, create, json!({ "name": create }));
        let args = change(&new["project"], figure, to[0], unlock);
        call(&mut h, "cad_propose", args)
    });
    h.kill();
    let (mut h, _) = Hand::start(&dir, &[]);
    for p in made {
        for already in [false, true] {
            let done = call(&mut h, "cad_apply", that(&p));
            assert_eq!(done["applied"]["already"], already);
            assert_eq!(done["version"], 2);
            assert_eq!(done["contentHash"], p["contentHash"]);
        }
    }
    assert!(h.end().0);
}
