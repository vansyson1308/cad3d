//! What is concluded of a motion, over the driver's whole way. It is one thing and a person's yes is
//! another: a yes says that somebody looked at a content and wants it kept, and a content whose way
//! is not proved may well be kept, to look into. Only what is here may be called passed.
//!
//! Each layer is one question with one answer. An answer that is missing is never a good one: what
//! was not looked at is blocked, what was looked at and not shown is inconclusive.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::problem::Problem;
use crate::proof::due;
use crate::review::Examined;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Status {
    /// Shown to be so, within what was worked out.
    Pass,
    /// There is a counterexample.
    Fail,
    /// Looked at, and neither shown nor refuted.
    Inconclusive,
    /// Could not be looked at: something is missing.
    Blocked,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Pass => "PASS",
            Status::Fail => "FAIL",
            Status::Inconclusive => "INCONCLUSIVE",
            Status::Blocked => "BLOCKED",
        }
    }
}

/// Every code a layer gives beside those of [`crate::problem::CODES`], and when.
pub const CODES: [(&str, &str); 11] = [
    (
        "path_unchecked",
        "the driver's whole way was not scanned for this very content",
    ),
    (
        "path_part_only",
        "what was scanned is only a part of the driver's way",
    ),
    (
        "bounds_unproven",
        "a joint was not shown to keep within its bounds at every angle",
    ),
    (
        "pose_unproven",
        "there are angles for which no single pose was shown",
    ),
    (
        "solid_missing",
        "a part has no solid, so it was tried against none",
    ),
    (
        "out_of_time",
        "the time for the scan was over before it was through",
    ),
    (
        "target_unchecked",
        "the way was not held against the target for this very content",
    ),
    (
        "target_unproven",
        "within its limits at every angle that was tried, and not shown to be so between them",
    ),
    (
        "samples_missing",
        "the table of where the tool goes lacks angles it has to have",
    ),
    (
        "contact_unproven",
        "a roller was not shown to stay on its cam as it has to at every angle",
    ),
    (
        "no_drive_trace",
        "there is no drive trace, so nothing is known of that layer",
    ),
];

/// One question, how it stands and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Layer {
    pub status: Status,
    /// Why it is no pass, or what to mind though it is one. A layer that is no pass has one at least.
    pub codes: Vec<&'static str>,
}

impl Layer {
    pub fn new(status: Status, codes: Vec<&'static str>) -> Layer {
        debug_assert!(status == Status::Pass || !codes.is_empty());
        Layer { status, codes }
    }
}

/// The layers of one motion, in the order they build on each other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conclusion(pub Vec<(&'static str, Layer)>);

/// The codes of what stands in the way of there being one pose for every angle.
pub fn unsolved(problems: &[Problem]) -> Vec<&'static str> {
    let mut all: Vec<&str> = Vec::new();
    for p in problems.iter().filter(|p| p.is_error()) {
        if !all.contains(&p.code) {
            all.push(p.code);
        }
    }
    all
}

fn freedom(solved: bool, unsolved: &[&'static str], scan: &Value) -> Layer {
    if !solved {
        let codes = match unsolved {
            [] => vec!["pose_unproven"],
            all => all.to_vec(),
        };
        return Layer::new(Status::Fail, codes);
    }
    if scan.is_null() {
        return Layer::new(Status::Blocked, vec!["path_unchecked"]);
    }
    let mut codes = Vec::new();
    if scan["wholeRange"] != true {
        codes.push("path_part_only");
    }
    if scan["noPose"] != json!([]) {
        codes.push("pose_unproven");
    }
    match codes.is_empty() {
        true => Layer::new(Status::Pass, codes),
        false => Layer::new(Status::Inconclusive, codes),
    }
}

fn clearance(scan: &Value) -> Layer {
    if scan.is_null() {
        return Layer::new(Status::Blocked, vec!["path_unchecked"]);
    }
    let joints: Vec<&Value> = scan["joints"].as_array().into_iter().flatten().collect();
    let bounds = |b: &str| joints.iter().any(|j| j["bounds"] == b);
    let mut found = Vec::new();
    if scan["counts"]["overlap"] != 0 || scan["verdict"] == "overlap" {
        found.push("path_overlap");
    }
    if bounds("past") {
        found.push("travel_exceeded");
    }
    if !found.is_empty() {
        return Layer::new(Status::Fail, found);
    }
    // Whatever is neither proved nor refuted. What a report does not say at all counts as open too.
    let mut open = Vec::new();
    if scan["wholeRange"] != true {
        open.push("path_part_only");
    }
    if scan["proved"] != true || scan["unproved"]["intervals"] != 0 {
        open.push("path_unproven");
    }
    if scan["noPose"] != json!([]) {
        open.push("pose_unproven");
    }
    if scan["withoutSolid"] != json!([]) {
        open.push("solid_missing");
    }
    let known = ["none", "within"];
    let told = |j: &&Value| known.contains(&j["bounds"].as_str().unwrap_or_default());
    if joints.is_empty() || !joints.iter().all(told) {
        open.push("bounds_unproven");
    }
    if !open.is_empty() && scan["work"]["ranOutOfTime"] == true {
        open.push("out_of_time");
    }
    if !open.is_empty() {
        return Layer::new(Status::Inconclusive, open);
    }
    if scan["coverage"] != "continuous" {
        return Layer::new(Status::Inconclusive, vec!["path_unproven"]);
    }
    let touching = scan["counts"]["touching"] != 0;
    let mind = touching.then_some("path_touching").into_iter().collect();
    Layer::new(Status::Pass, mind)
}

/// The layers a report tells of beside its own, where a model has them. See
/// [`crate::proof::Checked::told`].
const BESIDE: [&str; 2] = ["nominal", "contact"];

/// Such a layer where nothing is said of it.
pub(crate) fn unsaid(name: &str) -> Layer {
    let code = match name {
        "nominal" => "target_unchecked",
        _ => "path_unchecked",
    };
    Layer::new(Status::Blocked, vec![code])
}

/// What a report says of such a layer. What does not read as one was not looked at.
fn beside(name: &str, said: &Value) -> Layer {
    let known = |c: &str| {
        let all = crate::problem::CODES.iter().chain(&CODES);
        all.map(|k| k.0).find(|k| *k == c)
    };
    let codes = said["codes"].as_array().into_iter().flatten();
    let codes: Option<Vec<&'static str>> = codes.map(|c| known(c.as_str()?)).collect();
    match (
        serde_json::from_value::<Status>(said["status"].clone()),
        codes,
    ) {
        (Ok(s), Some(codes)) if (s == Status::Pass) == codes.is_empty() => Layer::new(s, codes),
        _ => unsaid(name),
    }
}

impl Conclusion {
    /// Of a mechanism that is `solved` or has `unsolved` in its way, and the whole report of a scan of
    /// it, null where there is none.
    pub fn of(solved: bool, unsolved: &[&'static str], scan: &Value) -> Conclusion {
        let mut all = vec![("freedom", freedom(solved, unsolved, scan))];
        for name in BESIDE {
            if let Some(said) = scan["way"]["layers"].get(name) {
                all.push((name, beside(name, said)));
            }
        }
        all.push(("clearance", clearance(scan)));
        Conclusion(all)
    }

    /// The same by what was found of the joints of `e`. A layer that the model has and the report does
    /// not tell of is told as missing.
    pub fn by(e: &Examined, scan: &Value) -> Conclusion {
        let (solved, unsolved) = match &e.study {
            Some(s) => (s.is_solved(), unsolved(&s.problems)),
            None => (false, vec!["no_motion"]),
        };
        let mut c = Conclusion::of(solved, &unsolved, scan);
        let last = c.0.pop();
        for name in due(&e.model) {
            if c.layer(name).is_none() {
                c.0.push((name, unsaid(name)));
            }
        }
        c.0.extend(last);
        c
    }

    pub fn layer(&self, name: &str) -> Option<&Layer> {
        let mut all = self.0.iter();
        all.find(|l| l.0 == name).map(|l| &l.1)
    }

    /// Passed only where every layer is, failed where one is.
    pub fn status(&self) -> Status {
        let any = |s: Status| self.0.iter().any(|l| l.1.status == s);
        match () {
            () if any(Status::Fail) => Status::Fail,
            () if any(Status::Blocked) => Status::Blocked,
            () if any(Status::Inconclusive) || self.0.is_empty() => Status::Inconclusive,
            () => Status::Pass,
        }
    }

    pub fn passes(&self) -> bool {
        self.status() == Status::Pass
    }

    pub fn told(&self) -> Value {
        let layers = self.0.iter().map(|(n, l)| (n.to_string(), json!(l)));
        json!({
            "status": self.status(),
            "of": "wholeRange",
            "layers": layers.collect::<serde_json::Map<_, _>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean() -> Value {
        json!({
            "wholeRange": true, "coverage": "continuous", "proved": true, "verdict": "clear",
            "counts": { "pairs": 1, "clear": 1, "touching": 0, "inconclusive": 0, "overlap": 0 },
            "unproved": { "intervals": 0, "degrees": 0.0 },
            "noPose": [], "withoutSolid": [], "joints": [{ "joint": "a", "bounds": "within" }],
            "work": { "ranOutOfTime": false },
        })
    }

    fn stands(scan: &Value) -> (Status, Vec<&'static str>) {
        let c = Conclusion::of(true, &[], scan);
        (c.status(), c.layer("clearance").unwrap().codes.clone())
    }

    #[test]
    fn whatever_is_not_shown_or_not_said_is_no_pass() {
        assert_eq!(stands(&clean()), (Status::Pass, vec![]));
        assert_eq!(
            stands(&Value::Null),
            (Status::Blocked, vec!["path_unchecked"])
        );
        for (at, to, code) in [
            ("/wholeRange", json!(false), "path_part_only"),
            ("/proved", json!(false), "path_unproven"),
            ("/unproved/intervals", json!(1), "path_unproven"),
            ("/noPose", json!([[1.0, 2.0]]), "pose_unproven"),
            ("/withoutSolid", json!(["a"]), "solid_missing"),
            ("/joints/0/bounds", json!("inconclusive"), "bounds_unproven"),
            ("/coverage", json!("partial"), "path_unproven"),
        ] {
            let mut v = clean();
            *v.pointer_mut(at).unwrap() = to;
            assert_eq!(stands(&v), (Status::Inconclusive, vec![code]), "{at}");
        }
        // A report that leaves something out does not get the good of it.
        for key in [
            "wholeRange",
            "proved",
            "unproved",
            "noPose",
            "withoutSolid",
            "joints",
            "coverage",
        ] {
            let mut v = clean();
            v.as_object_mut().unwrap().remove(key);
            assert_eq!(stands(&v).0, Status::Inconclusive, "{key}");
        }
        let mut v = clean();
        v["counts"]["overlap"] = json!(1);
        v["wholeRange"] = json!(false);
        assert_eq!(stands(&v), (Status::Fail, vec!["path_overlap"]));
        let mut v = clean();
        v["joints"][0]["bounds"] = json!("past");
        assert_eq!(stands(&v), (Status::Fail, vec!["travel_exceeded"]));
    }

    #[test]
    fn a_mechanism_that_is_not_settled_fails_whatever_was_scanned() {
        let c = Conclusion::of(false, &["underconstrained"], &clean());
        assert_eq!(c.status(), Status::Fail);
        assert_eq!(c.layer("freedom").unwrap().codes, vec!["underconstrained"]);
    }
}
