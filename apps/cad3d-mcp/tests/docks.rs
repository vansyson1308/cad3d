//! LightDocks and light traces through the protocol: the real program at the other end of the
//! official client. Expected volumes are worked out here from the figures.

mod common;

use common::{Agent, Dir, json_of, page, seen};
use lightdock::package::verify;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const HYSTERESIS: &str =
    include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-40-60.json");
const SINGLE: &str =
    include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-50-50.json");
const HOLD: &str = include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-hold.json");

async fn made(a: &Agent, name: &str) -> Value {
    let args = json!({ "name": name });
    a.call("cad_create_lightdock", args).await.value
}

async fn proposed(a: &Agent, p: &Value, set: Value) -> Value {
    let args = json!({ "project": p["project"], "version": p["version"], "set": set });
    a.call("cad_propose", args).await.value
}

async fn applied(a: &Agent, q: &Value) -> Value {
    let args =
        json!({ "project": q["project"], "proposal": q["proposal"], "version": q["baseVersion"] });
    a.call("cad_apply", args).await.value
}

fn failing(e: &Value) -> Vec<&Value> {
    let all = e["findings"].as_array().expect("findings").iter();
    all.filter(|f| f["severity"] != "caution").collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_covers_the_plug_sees_it_and_puts_it_right() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let can = a.call("cad_capabilities", Value::Null).await.value;
    let kinds = can["projectKinds"].as_array().expect("kinds");
    let kind = kinds.iter().find(|k| k["kind"] == "lightdock");
    let kind = kind.expect("LightDock is announced");
    assert_eq!(
        kind["figures"]["opening.width"]["range"],
        json!([0.5, 200.0])
    );
    assert_eq!(kind["signals"]["PB5"], "status_led");

    let p = made(&a, "Đèn báo").await;
    assert_eq!(
        (&p["already"], &p["status"]),
        (&json!(false), &json!("meetsRules"))
    );
    assert_eq!(made(&a, "Đèn báo").await["already"], true);
    let list = a.call("cad_list_projects", Value::Null).await.value;
    let mine = list["projects"].as_array().expect("a list").iter();
    let mine: Vec<&Value> = mine.filter(|x| x["kind"] == "lightdock").collect();
    assert_eq!((mine.len(), &mine[0]["project"]), (1, &p["project"]));

    // An opening of 8 for a plug of 12 by 8: two strips of 2 through a wall of 2.4.
    let q = proposed(&a, &p, json!({ "opening.width": 8 })).await;
    let bad = failing(&q["evaluation"]);
    assert_eq!((bad.len(), &bad[0]["code"]), (1, &json!("interference")));
    assert_eq!(bad[0]["elements"], json!(["base", "plug"]));
    let shared = bad[0]["value"].as_f64().expect("a volume");
    assert!((shared - 2.0 * 2.0 * 8.0 * 2.4).abs() < 1e-6, "{shared}");
    assert_eq!(q["changedFigures"][0]["path"], "opening.width");
    let look = json!({ "project": "Đèn báo", "proposal": q["proposal"], "views": ["right", "iso"], "seeThrough": ["lid"] });
    let clash = a.call("cad_preview", look).await;
    assert_eq!(clash.value["contentHash"], q["contentHash"]);
    assert_eq!(clash.pictures.len(), 2);
    assert!(clash.pictures.iter().all(|p| seen(p).2 > 0.1));

    let now = applied(&a, &q).await;
    let freeze = |now: &Value, name: &str| json!({ "project": now["project"], "version": now["version"], "name": name, "contentHash": now["contentHash"] });
    let r1 = a
        .call("cad_save_revision", freeze(&now, "Cửa hẹp"))
        .await
        .value;
    let pack = |r: &Value| json!({ "project": r["project"], "revision": r["revision"], "contentHash": r["contentHash"] });
    let e = a.refused("cad_export_verified", pack(&r1)).await;
    assert_eq!(e["code"], "blocked");

    let q = proposed(&a, &r1, json!({ "opening.width": 14 })).await;
    assert!(failing(&q["evaluation"]).is_empty());
    let now = applied(&a, &q).await;
    let r2 = a
        .call("cad_save_revision", freeze(&now, "Cửa rộng"))
        .await
        .value;
    assert_eq!(
        (&r2["revision"], &r2["already"]),
        (&json!("R2"), &json!(false))
    );
    let between = json!({ "project": r2["project"], "from": "R1", "to": "R2" });
    let c = a.call("cad_compare", between).await.value;
    assert_eq!(c["from"]["failing"][0]["code"], "interference");
    assert_eq!(c["to"]["failing"], json!([]));
    assert_eq!(c["changes"]["changes"][0]["to"], 14.0);

    let measured = json!({ "project": r2["project"], "revision": "R2", "measure": true });
    let m = a.call("cad_evaluate", measured).await.value;
    assert_eq!(m["measured"]["stepReadBack"]["assembly"]["solids"], 6);

    let done = a.call("cad_export_verified", pack(&r2)).await.value;
    let file = done["artifact"]["file"].as_str().expect("a file");
    let zip = std::fs::read(file).expect("the package");
    let back = verify(&zip, &Ctx::new()).expect("a whole package");
    assert_eq!(
        (back.manifest.revision.as_str(), back.read_back.len()),
        ("R2", 3)
    );
    // The same again gives the same file.
    let twice = a.call("cad_export_verified", pack(&r2)).await.value;
    assert_eq!(twice["artifact"], done["artifact"]);
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_post_that_only_touches_the_wall_reaches_the_agent_by_name() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = made(&a, "Đèn báo").await;
    let args = json!({ "project": p["project"], "version": p["version"], "name": "Đầu", "contentHash": p["contentHash"] });
    let r1 = a.call("cad_save_revision", args).await.value;
    // The right posts end at 14 + 22.5 = 36.5, where the room of a base 77.8 wide does.
    let q = proposed(&a, &r1, json!({ "shell.width": 77.8 })).await;
    let bad = failing(&q["evaluation"]);
    let named: Vec<&Value> = bad.iter().map(|f| &f["feature"]).collect();
    assert_eq!(named, ["post.NE", "post.SE"]);
    let why = bad[0]["message"].as_str().expect("words");
    assert!(why.starts_with("Trụ đỡ NE ở góc phải phía sau bo mạch"));
    assert!(why.contains("(“Vỏ, rộng” từ 78,8)"), "{why}");
    // Asked to be made and measured, it is refused for the same reason and not by the kernel.
    let build = json!({ "project": q["project"], "proposal": q["proposal"], "measure": true });
    let e = a.refused("cad_evaluate", build).await;
    assert_eq!(e["code"], "noShape");
    assert!(e.to_string().contains("Trụ đỡ NE"), "{e}");
    let between = json!({ "project": q["project"], "from": "R1", "proposal": q["proposal"] });
    let c = a.call("cad_compare", between).await.value;
    assert_eq!(c["to"]["failing"][0]["feature"], "post.NE");
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_trace_is_played_on_the_dock_and_changes_nothing() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let can = a.call("cad_capabilities", Value::Null).await.value;
    assert_eq!(
        can["lightTrace"]["tools"],
        json!(["cad_import_light_trace", "cad_light_frame"])
    );
    assert_eq!(
        (&can["lightTrace"]["schema"], &can["lightTrace"]["version"]),
        (&json!("hsa.light-trace"), &json!(1))
    );
    let p = made(&a, "Đèn báo").await;
    let bring = async |text: &str| {
        let args = json!({ "json": text });
        a.call("cad_import_light_trace", args).await.value
    };
    let one = bring(HYSTERESIS).await;
    assert_eq!(
        (&one["label"], &one["changes"]),
        (&json!("Dữ liệu thử"), &json!(2))
    );
    assert_eq!(
        one["content"],
        serde_json::from_str::<Value>(HYSTERESIS).expect("JSON")
    );
    assert_eq!(bring(HYSTERESIS).await["already"], true);
    let (two, other) = (bring(SINGLE).await, bring(HOLD).await);
    assert_eq!(two["changes"], 10);

    let play = |n: usize| json!({ "project": p["project"], "trace": one["trace"], "sample": n, "width": 640 });
    let mut lit = Vec::new();
    for n in [1, 6, 11] {
        let f = a.call("cad_light_frame", play(n)).await;
        assert_eq!(
            (&f.value["frame"]["sample"], &f.value["label"]),
            (&json!(n), &json!("Dữ liệu thử"))
        );
        assert_eq!(f.value["contentHash"], p["contentHash"]);
        assert_eq!(seen(&f.pictures[0]).0, 640);
        lit.push(f.value["led"]["on"].clone());
    }
    assert_eq!(lit, [json!(false), json!(true), json!(false)]);
    let both = |t: &Value| json!({ "project": p["project"], "trace": one["trace"], "sample": 2, "compareWith": t["trace"], "stateOnly": true });
    let c = a.call("cad_light_frame", both(&two)).await.value;
    assert_eq!(
        (&c["led"]["on"], &c["comparedWith"]["frame"]["on"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(c["comparedWith"]["differ"], json!([2, 4, 7, 9]));
    assert_eq!(
        a.refused("cad_light_frame", both(&other)).await["code"],
        "differentSamples"
    );
    let e = a.refused("cad_light_frame", play(12)).await;
    assert_eq!(e["code"], "noSample");

    // The project is as it was, down to its version.
    let now = a
        .call("cad_open", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(
        (&now["version"], &now["revisions"]),
        (&p["version"], &json!([]))
    );
    assert_eq!(now["traces"].as_array().map(Vec::len), Some(3));

    // What does not keep the contract is not put right.
    for (text, code) in [
        (
            HYSTERESIS.replace("\"version\":1", "\"version\":2"),
            "traceVersion",
        ),
        (HYSTERESIS.replace("[80,49", "[\"80\",49"), "traceValue"),
        (HYSTERESIS.replace("[80,49", "[49"), "traceLength"),
        ("{}".into(), "traceSchema"),
    ] {
        let e = a
            .refused("cad_import_light_trace", json!({ "json": text }))
            .await;
        assert_eq!(e["code"], code);
    }
    let sha = two["sha256"].clone();
    let e = a
        .refused(
            "cad_import_light_trace",
            json!({ "json": HYSTERESIS, "sha256": sha }),
        )
        .await;
    assert_eq!(e["code"], "traceAltered");
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_agents_and_the_page_change_one_dock_in_turn() {
    let dir = Dir::new();
    let (a, b) = (
        Agent::start(&dir, "one").await,
        Agent::start(&dir, "two").await,
    );
    let p = made(&a, "Chung").await;
    let id = p["project"].as_str().expect("an id").to_string();
    let one = proposed(&a, &p, json!({ "shell.height": 30 })).await;
    let two = proposed(&b, &p, json!({ "shell.width": 84 })).await;
    // The page is quicker than both.
    let port = a.port().await;
    let ask =
        |what: &str, body: Value| page(port, "POST", &format!("/api/docks/{id}/{what}"), body);
    let own = json_of(&ask(
        "propose",
        json!({ "version": 1, "set": { "lid.gap": 0.4 } }),
    ));
    let body = json!({ "proposal": own["proposal"]["id"], "version": 1 });
    assert_eq!(ask("apply", body).status, 200);
    for (agent, q) in [(&a, &one), (&b, &two)] {
        let args = json!({ "project": id, "proposal": q["proposal"], "version": 1 });
        let e = agent.refused("cad_apply", args).await;
        assert_eq!(
            (&e["code"], &e["last"]["by"]),
            (&json!("conflict"), &json!("browser"))
        );
    }
    let now = b
        .call("cad_open", json!({ "project": "Chung" }))
        .await
        .value;
    assert_eq!(now["draft"]["spec"]["shell"]["height"], 26.0);
    let done = applied(&b, &proposed(&b, &now, json!({ "shell.width": 84 })).await).await;
    let spec = &done["draft"]["spec"];
    assert_eq!(
        (&spec["shell"]["width"], &spec["lid"]["gap"]),
        (&json!(84.0), &json!(0.4))
    );
    let back = a
        .call(
            "cad_undo",
            json!({ "project": id, "version": done["version"] }),
        )
        .await
        .value;
    assert_eq!(back["draft"]["spec"]["shell"]["width"], 80.0);
    a.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_belongs_to_the_other_kind_is_refused_with_words() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let dock = made(&a, "Trùng tên").await;
    let plate = a
        .call("cad_create_plate", json!({ "name": "Trùng tên" }))
        .await
        .value;
    let code = async |tool: &str, args: Value| a.refused(tool, args).await["code"].clone();
    assert_eq!(
        code("cad_open", json!({ "project": "Trùng tên" })).await,
        "ambiguous"
    );
    assert_eq!(
        code("cad_search", json!({ "project": dock["project"] })).await,
        "platesOnly"
    );
    let look = json!({ "project": plate["project"], "seeThrough": ["lid"] });
    assert_eq!(code("cad_preview", look).await, "badRequest");
    let trace = a
        .call("cad_import_light_trace", json!({ "json": HOLD }))
        .await
        .value;
    let play = json!({ "project": plate["project"], "trace": trace["trace"], "sample": 1 });
    assert_eq!(code("cad_light_frame", play).await, "docksOnly");
    let play = json!({ "project": dock["project"], "trace": "t-0000000000000000", "sample": 1 });
    assert_eq!(code("cad_light_frame", play).await, "traceNotFound");
    let ask = |set: Value| json!({ "project": dock["project"], "version": 1, "set": set });
    assert_eq!(
        code("cad_propose", ask(json!({ "led.x": 1 }))).await,
        "locked"
    );
    assert_eq!(
        code("cad_propose", ask(json!({ "measured.led": true }))).await,
        "measuredIsTheUsers"
    );
    assert_eq!(
        code("cad_propose", ask(json!({ "plate.width": 1 }))).await,
        "refused"
    );
    a.stop().await;
}
