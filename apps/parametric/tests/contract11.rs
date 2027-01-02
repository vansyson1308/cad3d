//! docs/round11-contract.json, the policy and the schemas it names, held to its fixtures and to the
//! contract it lies over. A run has to be on its way and in time, and the two are told apart: the figures
//! of the way go by the same judge as those of round 10.1, those of the clock by whole numbers, while
//! the fixtures were worked out by closed forms and in fractions elsewhere.

mod common;

use std::collections::BTreeSet;

use common::clock::{judged, limit, said_of, steps, target_of};
use common::json_schema::fits;
use common::put;
use common::round10::read;
use lightdock::spec::sha256_hex;
use parametric::target::Target;
use serde_json::{Map, Value, json};

const KINDS: [&str; 5] = ["draw", "travel", "lift", "lower", "dwell"];
/// The least time that hsa.drive-trace/v1 tells apart, us.
const TICK: i64 = 1;
/// What the second form of the policy has over the first.
const NEW: [&str; 2] = ["deadline", "phase"];

fn ours(name: &str) -> Value {
    read(&format!("apps/parametric/tests/fixtures/round11/{name}"))
}

fn contract() -> Value {
    read("docs/round11-contract.json")
}

fn code_of(at: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    sha256_hex(&std::fs::read(format!("{root}{at}")).expect(at))
}

fn shaped(name: &str, v: &Value) -> bool {
    let all = contract();
    let s = read(all["files"]["schemas"][name].as_str().expect("a file"));
    assert_eq!(s["$id"], name);
    fits(&s, &s, v)
}

fn policy() -> Value {
    read("docs/timed-policy.v2.json")
}

fn names(v: &Value) -> Vec<&str> {
    let all = v.as_array().expect("a list").iter();
    all.map(|n| n.as_str().expect("a name")).collect()
}

#[test]
fn it_lies_over_the_contract_of_round_10_and_leaves_it_as_it_was() {
    let c = contract();
    let below = &c["extends"];
    let file = below["file"].as_str().expect("a file");
    assert_eq!(below["sha256"], code_of(file));
    assert_eq!(read(file)["contractVersion"], below["contractVersion"]);
    // The bytes that round 10.1 was judged by. They are never written anew.
    let also = below["also"].as_object().expect("files");
    assert_eq!(
        also["docs/timed-policy.v1.json"],
        "74733a828ad28086456caa94315cf8d0d1e07c30f3cbee477249f0f2e5980a14"
    );
    assert_eq!(
        below["sha256"],
        "70adab3246843a08a214c506a4d63f801142fc7e4ef797f9626cd7a71039ed17"
    );
    for (file, sum) in also {
        assert_eq!(*sum, code_of(file), "{file}");
    }
    let changes = c["changes"].as_array().expect("changes");
    let last = changes.last().expect("one");
    assert_eq!(last["contractVersion"], c["contractVersion"]);

    let files = &c["files"];
    for (name, at) in files["schemas"].as_object().expect("schemas") {
        let s = read(at.as_str().expect("a file"));
        assert_eq!(s["$id"], *name);
        assert!(files["whose"][name].is_string(), "{name}");
    }
    for of in ["data", "fixtures"] {
        for at in files[of].as_object().expect("files").keys() {
            if at.ends_with(".zip") {
                let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
                let bytes = std::fs::read(format!("{root}{at}")).expect("the package");
                assert!(bytes.starts_with(b"PK"), "{at}");
            } else {
                read(at);
            }
        }
    }
    let checkers = &c["checkers"];
    let file = checkers["file"].as_str().expect("a file");
    assert_eq!(checkers["sha256"], code_of(file));
}

/// Every wheel that a check reads with is told by the code of its bytes, for both systems.
#[test]
fn what_the_checks_read_with_is_pinned_by_its_bytes() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let c = contract();
    let file = c["checkers"]["file"].as_str().expect("a file");
    let text = std::fs::read_to_string(format!("{root}{file}")).expect("the file");
    let text = text.replace("\\\n", " ");
    let lines = text.lines().map(str::trim);
    let all: Vec<&str> = lines
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert!(all.len() > 5, "{all:?}");
    for line in &all {
        let codes: Vec<&str> = line
            .split("--hash=sha256:")
            .skip(1)
            .map(str::trim)
            .collect();
        let whole = |c: &&str| c.len() == 64 && c.bytes().all(|b| b.is_ascii_hexdigit());
        assert!(line.contains("==") && !codes.is_empty(), "{line}");
        assert!(codes.iter().all(whole), "{line}");
    }
    let one = |name: &str| {
        let found = all.iter().find(|l| l.starts_with(&format!("{name}==")));
        found
            .and_then(|l| l.split_whitespace().next())
            .expect("it is there")
    };
    assert_eq!(one("cadquery-ocp"), "cadquery-ocp==8.0.1.2.0");
    assert_eq!(one("cadquery-ocp-proxy"), "cadquery-ocp-proxy==8.0.1.2.0");
}

#[test]
fn the_policy_keeps_the_nine_checks_and_adds_two() {
    let (new, old) = (policy(), read("docs/timed-policy.v1.json"));
    assert!(shaped("hsa.timed-policy/v2", &new));
    let (now, before) = (
        new["checks"].as_object().expect("checks"),
        old["checks"].as_object().expect("checks"),
    );
    assert_eq!((now.len(), before.len()), (11, 9));
    for (name, is) in before {
        for k in ["unit", "bound", "limit", "of", "is"] {
            assert_eq!(now[name][k], is[k], "{name}.{k}");
        }
        assert_eq!(now[name]["limitBy"], Value::Null, "{name}");
    }
    assert_eq!(
        now["deadline"]["limitBy"],
        json!({ "beats": 1, "clockTicks": 1 })
    );
    let phase = &now["phase"];
    assert_eq!(
        (&phase["limit"], &phase["unit"], &phase["limitBy"]),
        (&json!(0), &json!("step"), &Value::Null)
    );
    // Every check is of one verdict and of one only.
    let of = |v: &str| names(&new["verdicts"][v]);
    let (path, time) = (of("onPath"), of("onTime"));
    let all: BTreeSet<&str> = path.iter().chain(&time).copied().collect();
    assert_eq!(all.len(), path.len() + time.len());
    assert!(now.keys().all(|k| all.contains(k.as_str())));
    assert_eq!(time, ["turns", "order", "deadline", "phase"]);
}

/// What `of` of the checks of a run come to together.
fn verdict(checks: &Map<String, Value>, of: &[&str]) -> &'static str {
    let has = |s: &str| of.iter().any(|n| checks[*n]["status"] == s);
    match (has("FAIL"), has("BLOCKED"), has("INCONCLUSIVE")) {
        (true, _, _) => "FAIL",
        (_, true, _) => "BLOCKED",
        (_, _, true) => "INCONCLUSIVE",
        _ => "PASS",
    }
}

/// The first rule for reports by the clock that `v` breaks, of a target with segments of `kinds`.
fn run_breaks(v: &Value, policy: &Value, sha256: &str, kinds: &[&str]) -> Option<&'static str> {
    let checks = v["checks"].as_object().expect("checks");
    let of_policy = |name: &str| &policy["checks"][name];
    let least = |name: &str| of_policy(name)["bound"] == "least";
    let is = |v: &Value, s: &str| v["status"] == s;
    for (name, c) in checks {
        let within = match (c["value"].as_f64(), c["limit"].as_f64()) {
            (Some(v), Some(l)) => Some(if least(name) { v >= l } else { v <= l }),
            _ => None,
        };
        let good = match (name.as_str(), c["status"].as_str().expect("a status")) {
            ("order", _) => c["value"].is_null(),
            (name, "PASS") if c["value"].is_null() => said_of(name).is_some(),
            ("deadline" | "phase", "FAIL") if c["value"].is_null() => true,
            (_, "PASS") => within == Some(true),
            (_, "FAIL") => within == Some(false),
            _ => true,
        };
        if !good {
            return Some("run_check");
        }
    }
    for (name, c) in checks {
        let Some(of) = said_of(name) else { continue };
        let applies = of.iter().any(|k| kinds.contains(k));
        if applies == (is(c, "PASS") && c["value"].is_null()) || (!applies && !is(c, "PASS")) {
            return Some("run_applies");
        }
    }
    let wider = |(name, c): (&String, &Value)| {
        let own = of_policy(name)["limit"].as_f64();
        own.zip(c["limit"].as_f64())
            .is_some_and(|(own, is)| if least(name) { is < own } else { is > own })
    };
    let s = &v["schedule"];
    let n = |k: &str| s[k].as_f64().expect("a figure");
    let due = s
        .is_object()
        .then(|| n("cycleUs") / n("stepsPerTurn") + n("tickUs"));
    if v["policy"]["sha256"] != sha256
        || checks.iter().any(wider)
        || due.is_some_and(|due| checks["deadline"]["limit"].as_f64() != Some(due))
    {
        return Some("run_limit");
    }
    let rows = v["turnEnds"].as_array().expect("rows");
    if s.is_null() && (checks.values().any(|c| is(c, "PASS")) || !rows.is_empty()) {
        return Some("run_schedule");
    }
    let layers = v["layers"].as_object().expect("layers");
    if s.is_object() {
        let near = |a: &Value, b: f64| a.as_f64().is_some_and(|a| (a - b).abs() < 1e-6);
        let (mut worst, mut behind) = (Some(0.0_f64), Some(0));
        let mut followed = true;
        for (k, r) in rows.iter().enumerate() {
            let due = n("startUs") + (k + 1) as f64 * n("cycleUs");
            let off = r["stepUs"].as_f64().map(|us| us - due);
            let told = match off {
                Some(off) => near(&r["offUs"], off),
                None => r["offUs"].is_null(),
            };
            if r["turn"] != k + 1
                || !near(&r["dueUs"], due)
                || !told
                || r["model"].is_null() != r["behindDeg"].is_null()
                || r["behindSteps"].is_null() != (r["model"].is_null() || off.is_none())
            {
                return Some("run_turns");
            }
            worst = worst.zip(off).map(|(w, off)| w.max(off.abs()));
            let lost = r["behindSteps"].as_i64();
            behind = behind.zip(lost).map(|(w, b)| w.max(b.abs()));
            followed &= r["model"].is_i64();
        }
        let looked = |c: &str| ["PASS", "FAIL"].iter().any(|s| is(&checks[c], s));
        let same = |c: &str, due: Option<f64>| match due {
            Some(due) => near(&checks[c]["value"], due),
            None => checks[c]["value"].is_null(),
        };
        let blind = looked("phase") || ["PASS", "FAIL"].iter().any(|s| is(&layers["stepLoss"], s));
        if rows.len() as f64 != n("turns")
            || (looked("deadline") && !same("deadline", worst))
            || (looked("phase") && !same("phase", behind.map(|b| b as f64)))
            || (!followed && blind)
        {
            return Some("run_turns");
        }
    }
    let same = |layer: &str, due: &str| {
        ["PASS", "FAIL"]
            .iter()
            .all(|s| is(&layers[layer], s) == (due == *s))
    };
    let of = |v: &str| verdict(checks, &names(&policy["verdicts"][v]));
    let both = verdict(layers, &["onPath", "onTime"]);
    if !same("onPath", of("onPath")) || !same("onTime", of("onTime")) || !same("timed", both) {
        return Some("run_verdicts");
    }
    let from_nowhere = |(name, l): (&String, &Value)| {
        l["basis"].is_null() != is(l, "BLOCKED")
            || (l["basis"] == "inherited" && name.as_str() != "mechanical")
    };
    if layers.iter().any(from_nowhere) {
        return Some("run_basis");
    }
    let traces = v["traces"].as_array().expect("traces");
    let ran = |t: &Value| t["commands"] == "firmware_simulated";
    if traces
        .iter()
        .any(|t| ran(t) && t["firmwareSha256"].is_null())
    {
        return Some("run_firmware");
    }
    let whole =
        layers.values().all(|l| is(l, "PASS")) && !traces.is_empty() && traces.iter().all(ran);
    let broken = layers.values().any(|l| is(l, "FAIL"));
    ((v["overall"] == "PASS") != whole || (v["overall"] == "FAIL") != broken)
        .then_some("run_overall")
}

#[test]
fn a_report_that_breaks_a_rule_is_told_by_that_rule() {
    let (all, policy, sum) = (
        ours("integration.shape.json"),
        policy(),
        code_of("docs/timed-policy.v2.json"),
    );
    let good = &all["good"];
    assert!(shaped("hsa.path-integration/v3", good));
    assert_eq!(run_breaks(good, &policy, &sum, &KINDS), None);
    let mut seen = BTreeSet::new();
    for case in all["cases"].as_array().expect("cases") {
        let kinds = case["kinds"].as_array().map(|_| names(&case["kinds"]));
        let mut v = good.clone();
        for (path, to) in case["set"].as_object().expect("a set") {
            put(&mut v, path, to);
        }
        for path in names(&case["nulls"]) {
            let at = format!("/{}", path.replace('.', "/"));
            *v.pointer_mut(&at).expect("it is there") = Value::Null;
        }
        let found = match shaped("hsa.path-integration/v3", &v) {
            true => run_breaks(&v, &policy, &sum, &kinds.unwrap_or(KINDS.to_vec())),
            false => Some("shape"),
        };
        assert_eq!(found, case["due"].as_str(), "{}", case["name"]);
        seen.extend(found.map(String::from));
    }
    let rules = contract();
    for rule in rules["rules"].as_object().expect("rules").keys() {
        assert!(seen.contains(rule), "{rule}");
    }
    // A report of round 10.1 stays one of round 10.1, and is none of the third form.
    let old = read("apps/parametric/tests/fixtures/round10-1/integration.shape.json");
    assert!(common::round10::shaped(
        "hsa.path-integration/v2",
        &old["good"]
    ));
    assert!(!shaped("hsa.path-integration/v3", &old["good"]));
}

/// By how many parts of a beat `n * per_turn` steps are off the time at which that turn is due: whole
/// numbers all through, one part being one microsecond over `per_turn`.
fn off(first: i64, last: i64, n: i64, per_turn: i64, cycle: i64) -> i64 {
    per_turn * (last - first) - (n * per_turn - 1) * cycle
}

fn in_time(off: i64, per_turn: i64, cycle: i64) -> bool {
    off.abs() <= cycle + per_turn * TICK
}

/// What the clock says of `run`: the figures of the two checks, and a row for each turn.
fn ends(t: &Target, run: &Value) -> ([Value; 2], Vec<Value>) {
    let int = |k: &str| run[k].as_i64().expect("a whole number");
    let (per, turns, cycle) = (int("stepsPerTurn"), int("turns"), int("cycleUs"));
    let whole = |us: f64| {
        assert!((us - us.round()).abs() < 1e-6, "{us}");
        us.round() as i64
    };
    let all: Vec<(i64, i64)> = steps(run).iter().map(|s| (whole(s.0), s.1)).collect();
    let first = all[0].0;
    let zero = run["zeroDeg"].as_f64().unwrap_or(t.phase);
    let ahead = run["ahead"].as_i64().unwrap_or(0);
    let place = |k: i64| t.at(zero + (k + ahead) as f64 * 360.0 / per as f64).at;
    let (mut worst, mut lost, mut never, mut rows) = (0, 0, false, Vec::new());
    for n in 1..=turns {
        let end = all.get((n * per - 1) as usize);
        let last = end.map(|s| s.0);
        // Steps of the model right after that step: these runs begin with the model at 0.
        let behind = end.map(|s| n * per - s.1);
        lost = lost.max(behind.unwrap_or(0).abs());
        let off = last.map(|last| off(first, last, n, per, cycle));
        worst = worst.max(off.unwrap_or(0).abs());
        never |= off.is_none();
        // Due at first - beat + n * cycle: what came by then, again in whole numbers.
        let by = |us: i64| per * (us - first) <= (n * per - 1) * cycle;
        let sent = all.iter().take_while(|s| by(s.0)).count();
        let model = if sent > 0 { all[sent - 1].1 } else { 0 };
        let (p, from) = (place(model), place(0));
        let d: f64 = (0..3).map(|c| (p[c] - from[c]).powi(2)).sum();
        rows.push(json!({
            "turn": n,
            "dueUs": first as f64 + ((n * per - 1) * cycle) as f64 / per as f64,
            "stepUs": last,
            "offUs": off.map(|o| o as f64 / per as f64),
            "sent": sent,
            "model": model,
            "behindDeg": (n * per - model) as f64 * 360.0 / per as f64,
            "behindSteps": behind,
            "closingMm": d.sqrt(),
        }));
    }
    let word = |good: bool| if good { "PASS" } else { "FAIL" };
    let value = (!never).then(|| worst as f64 / per as f64);
    let limit = cycle as f64 / per as f64 + TICK as f64;
    let deadline = word(!never && in_time(worst, per, cycle));
    let phase = word(!never && lost == 0);
    (
        [
            json!({ "status": deadline, "value": value, "limit": limit }),
            json!({ "status": phase, "value": (!never).then_some(lost), "limit": 0 }),
        ],
        rows,
    )
}

fn same(a: &Value, b: &Value, by: f64) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() < by,
        _ => a == b,
    }
}

#[test]
fn a_run_is_on_its_way_and_in_time_and_each_is_told_apart() {
    let (all, policy) = (ours("timed-cases.json"), policy());
    let mut seen = BTreeSet::new();
    for case in all["cases"].as_array().expect("cases") {
        let name = case["name"].as_str().expect("a name");
        let t = target_of(case);
        let due = case["checks"].as_object().expect("checks");
        let found = judged(&t, &case["run"]);
        assert_eq!(due.len(), 11);
        for (check, is) in due.iter().filter(|c| !NEW.contains(&c.0.as_str())) {
            let of = &policy["checks"][check];
            assert_eq!(is["limit"].as_f64(), limit(check, of, &t.value()), "{name}");
            let Some(told) = is["value"].as_f64() else {
                let good = found
                    .get(check)
                    .is_none_or(|order| order["astray"] == false);
                assert_eq!(is["status"] == "PASS", good, "{name}: {check}");
                continue;
            };
            let ours = found[check]["value"].as_f64().expect("a figure");
            assert!((ours - told).abs() < 1e-9, "{name}: {check} is {ours}");
            let limit = is["limit"].as_f64().expect("a limit");
            let within = match of["bound"].as_str() {
                Some("least") => told >= limit,
                _ => told <= limit,
            };
            let open = check == "turns" && found["order"]["astray"] == false;
            let status = match (within, open) {
                (true, _) => "PASS",
                (_, true) => "INCONCLUSIVE",
                _ => "FAIL",
            };
            assert_eq!(is["status"], status, "{name}: {check}");
        }
        let (new, rows) = ends(&t, &case["run"]);
        for (check, is) in NEW.iter().zip(&new) {
            for k in ["status", "value", "limit"] {
                assert!(
                    same(&is[k], &due[*check][k], 1e-6),
                    "{name}: {check}, {k} is {is}"
                );
            }
        }
        let told = case["turnEnds"].as_array().expect("rows");
        assert_eq!(rows.len(), told.len(), "{name}");
        for (r, told) in rows.iter().zip(told) {
            for (k, is) in r.as_object().expect("a row") {
                assert!(same(is, &told[k], 1e-6), "{name}: {k} is {is} in {told}");
            }
        }
        let of = |v: &str| verdict(due, &names(&policy["verdicts"][v]));
        let every: Vec<&str> = due.keys().map(String::as_str).collect();
        let nine: Vec<&str> = every.iter().filter(|c| !NEW.contains(c)).copied().collect();
        for (k, is) in [
            ("onPath", of("onPath")),
            ("onTime", of("onTime")),
            ("timed", verdict(due, &every)),
            ("byPolicyV1", verdict(due, &nine)),
        ] {
            assert_eq!(case[k], is, "{name}: {k}");
        }
        seen.insert((
            case["byPolicyV1"].as_str().expect("one").to_string(),
            of("onPath"),
            of("onTime"),
        ));
    }
    // On its way and late, and that is news; in time and off its way; both.
    for due in [
        ("PASS", "PASS", "FAIL"),
        ("FAIL", "FAIL", "PASS"),
        ("PASS", "PASS", "PASS"),
    ] {
        assert!(
            seen.contains(&(due.0.to_string(), due.1, due.2)),
            "{due:?} of {seen:?}"
        );
    }
}

/// Step 9600 and all after it come a whole second late, the tool at rest: the run that version 9 of the
/// contract of round 10 passes. It is as much on its way as ever, and refused for the clock alone.
#[test]
fn the_last_step_may_not_come_a_second_late() {
    let all = ours("timed-cases.json");
    let cases = all["cases"].as_array().expect("cases");
    let of = |name: &str| cases.iter().find(|c| c["name"] == name).expect("a case");
    let (good, late) = (of("onTime"), of("lastStepASecondLate"));
    assert_eq!(
        (&late["run"]["stepsPerTurn"], &late["run"]["turns"]),
        (&json!(3200), &json!(3))
    );
    assert_eq!(late["byPolicyV1"], "PASS");
    assert_eq!(
        (&late["onPath"], &late["onTime"]),
        (&json!("PASS"), &json!("FAIL"))
    );
    let failed = |c: &Value| -> Vec<String> {
        let all = c["checks"].as_object().expect("checks").iter();
        all.filter(|c| c.1["status"] == "FAIL")
            .map(|c| c.0.clone())
            .collect()
    };
    assert_eq!(failed(late), ["deadline"]);
    assert_eq!(failed(good), Vec::<String>::new());
    let (now, before) = (
        judged(&target_of(late), &late["run"]),
        judged(&target_of(good), &good["run"]),
    );
    for check in names(&policy()["verdicts"]["onPath"]) {
        assert!(
            same(&now[check]["value"], &before[check]["value"], 1e-9),
            "{check}"
        );
    }
}

/// The model of the drive loses one step at step 9500, where the tool hardly moves. Version 9 passes that
/// run too: the step is less than the tolerance, the tool closes, and one step may be missing at the end
/// of a turn. It is refused for that step alone.
#[test]
fn not_one_step_may_be_lost() {
    let all = ours("timed-cases.json");
    let cases = all["cases"].as_array().expect("cases");
    let of = |name: &str| cases.iter().find(|c| c["name"] == name).expect("a case");
    let (good, lost) = (of("onTime"), of("oneStepLostAtRest"));
    assert_eq!(lost["byPolicyV1"], "PASS");
    assert_eq!(
        (&lost["onPath"], &lost["onTime"]),
        (&json!("PASS"), &json!("FAIL"))
    );
    let checks = lost["checks"].as_object().expect("checks");
    let failed: Vec<&String> = checks
        .iter()
        .filter(|c| c.1["status"] == "FAIL")
        .map(|c| c.0)
        .collect();
    assert_eq!(failed, ["phase"]);
    let steps = |c: &Value| -> Vec<Value> {
        let rows = c["turnEnds"].as_array().expect("rows").iter();
        rows.map(|r| r["behindSteps"].clone()).collect()
    };
    assert_eq!(steps(good), [json!(0), json!(0), json!(0)]);
    assert_eq!(steps(lost), [json!(0), json!(0), json!(1)]);
    // A run whose last step comes as late as it may is a step short when its turn is due, just as one that
    // lost a step is. Once that step has come the two are told apart.
    let last = |name: &str| of(name)["turnEnds"][2].clone();
    let (late, off) = (last("fineBeatLastTickIn"), last("oneStepLostAtRest"));
    assert_eq!(late["behindDeg"], off["behindDeg"]);
    assert_eq!(
        (&late["behindSteps"], &off["behindSteps"]),
        (&json!(0), &json!(1))
    );
    assert_eq!(of("fineBeatLastTickIn")["timed"], "PASS");
    // What the shaft stood off before the run is no step the run has lost, and it is in the way.
    let before = of("aStepOffBeforeTheRun");
    assert_eq!(steps(before), [json!(0), json!(0), json!(0)]);
    let far = |c: &Value| c["checks"]["xyMax"]["value"].as_f64().expect("a figure");
    assert!(far(before) > 1.5 * far(good));
    assert_eq!(before["timed"], "PASS");
}

/// Every rate that a drive of these programs may have: 200 to 6400 steps a turn by eights, a beat of
/// whole halves of a microsecond, at most 5000 steps a second. A step on its beat, told in whole
/// microseconds, is in time; at either side of the limit the last tick that is in time and the first that
/// is not are where the fractions put them.
#[test]
fn both_sides_of_the_limit_hold_at_every_rate() {
    let all = ours("timed-cases.json");
    for e in all["edges"].as_array().expect("edges") {
        let int = |k: &str| e[k].as_i64().expect("a whole number");
        let (per, cycle, first, n) = (
            int("stepsPerTurn"),
            int("cycleUs"),
            int("firstStepUs"),
            int("turn"),
        );
        let good = |us: i64| in_time(off(first, us, n, per, cycle), per, cycle);
        let (from, to) = (int("earliestUs"), int("latestUs"));
        assert!(good(from) && good(to), "{e}");
        assert!(!good(from - 1) && !good(to + 1), "{e}");
    }
    let mut rates = 0;
    for per in (200..=6400).step_by(8) {
        for halves in [400, 401, 625, 999, 2000, 2001, 9375, 40001] {
            let cycle = per * halves / 2;
            for (start, n) in [(0, 1), (0, 3), (1, 2)] {
                // Times in halves of a microsecond, told rounded down as the trace tells them.
                let at = |k: i64| (start + k * halves).div_euclid(2);
                let (first, last) = (at(1), at(n * per));
                let good = |us: i64| in_time(off(first, us, n, per, cycle), per, cycle);
                assert!(good(last), "{per} {halves}");
                // One beat and a tick later is the last that may still be in time, two ticks more never are.
                let beat = halves.div_euclid(2);
                assert!(good(last + beat) && good(last - beat), "{per} {halves}");
                assert!(
                    !good(last + beat + 3) && !good(last - beat - 3),
                    "{per} {halves}"
                );
                rates += 1;
            }
        }
    }
    assert_eq!(rates, 776 * 8 * 3);
}

/// Where two steps come at one time there is no schedule to hold anything to.
#[test]
fn what_no_clock_can_be_read_off_is_not_judged() {
    let all = ours("timed-cases.json");
    for case in all["unusable"].as_array().expect("cases") {
        assert_eq!(case["timed"], "BLOCKED");
        if case["run"].is_null() {
            continue;
        }
        let at = steps(&case["run"]);
        assert!(at.windows(2).any(|w| w[1].0 <= w[0].0), "{}", case["name"]);
    }
}
