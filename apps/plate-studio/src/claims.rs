//! What a program says of who gave the figures of a model, read and held to what there is.
//!
//! Each line names one figure, or with a `*` many places of a target at once: a way has ten or a
//! hundred segments, and the same is to be said of most of them. The line that names a place goes
//! before every other, and the narrower of two that fit it before the wider. Where neither is, and
//! they say different things, nothing is chosen between them.
//!
//! What nobody chose is not spoken of by a `*`: what was left out, what the format leaves no choice
//! of, and what follows from the rest by the rules of [`parametric::places`].

use std::collections::{BTreeMap, BTreeSet};

use parametric::model::Model;
use parametric::places::{self, Arrived, PREFIX, Place};
use parametric::target::Target;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::one_line;
use crate::sources::{By, TARGET, kept_as};

/// How long the words of a program may be, in characters.
pub const MAX_WORDS: usize = 200;
/// From how many others a figure may be said to follow.
pub const MAX_FROM: usize = 8;
/// How many segments a refusal names that there are.
const NAMED: usize = 12;

/// Who gave a figure, as a claim has it.
#[derive(Clone, Debug, PartialEq)]
pub enum Says {
    By(By),
    /// It was worked out of these, each by its path.
    From(Vec<String>),
    /// Nobody: it was left out and has its usual value. No program can say so, see [`claims_of`].
    Usual,
}

/// One figure by what it is kept as, who gave it, and in which words that was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    pub id: String,
    pub says: Says,
    pub words: String,
}

pub type Claims = Vec<Claim>;

/// One thing that is wrong with what a program says of a source.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Wrong {
    pub code: &'static str,
    /// Where in the request.
    pub path: String,
    pub reason: String,
    pub remedy: String,
}

impl Wrong {
    pub fn message(&self) -> String {
        format!("{}: {} {}", self.path, self.reason, self.remedy)
    }

    pub fn new(
        code: &'static str,
        of: &str,
        reason: impl Into<String>,
        remedy: impl Into<String>,
    ) -> Wrong {
        Wrong {
            code,
            path: format!("sources.{of}"),
            reason: reason.into(),
            remedy: remedy.into(),
        }
    }
}

/// What may be spoken of.
pub struct Scope<'a> {
    /// What a figure that is no place of a target is kept as, by its path. None where there is none.
    pub known: &'a dyn Fn(&str) -> Option<String>,
    /// The target, with what it was sent without.
    pub target: Option<(&'a Target, &'a Arrived)>,
    /// What to say where there is no such figure.
    pub remedy: &'static str,
}

/// Who gave which figure of `m`, which came as `arrived`, as a program `said` it.
pub fn claims(
    said: &BTreeMap<String, Value>,
    m: &Model,
    arrived: &Arrived,
) -> Result<Claims, Vec<Wrong>> {
    let known = |path: &str| {
        let there = |id: &String| m.parameters.contains_key(id);
        kept_as(path).filter(there)
    };
    let remedy = match m.target {
        None => "Chỉ khai nguồn cho tham số có trong mô hình, dạng parameters.ID.",
        Some(_) => {
            "Chỉ khai nguồn cho tham số có trong mô hình, dạng parameters.ID, cho target và cho từng chỗ của target."
        }
    };
    let scope = Scope {
        known: &known,
        target: m.target.as_ref().map(|t| (t, arrived)),
        remedy,
    };
    claims_of(said, &scope)
}

/// One line with a `*`.
struct Many<'a> {
    path: &'a str,
    steps: Vec<&'a str>,
    says: Says,
    words: String,
}

/// Whether `steps`, which may have a `*`, have all of `of`, which may have some too: one `*` stands
/// for one step, and at the end for all that come.
fn has(steps: &[&str], of: &[&str]) -> bool {
    let last = steps.len() - 1;
    steps.iter().enumerate().all(|(k, s)| match of.get(k) {
        None => false,
        Some(_) if *s == "*" && k == last => true,
        Some(o) => (*s == "*" || s == o) && (k < last || of.len() == steps.len()),
    })
}

/// Who gave each figure as a program `said` it, by path, each `{by, evidence}` with the evidence in
/// words, or `{by: "derived", from, evidence}`; or all that is wrong with it. Every other sort of
/// evidence is the server's own to note.
pub fn claims_of(said: &BTreeMap<String, Value>, scope: &Scope) -> Result<Claims, Vec<Wrong>> {
    let none = Arrived::default();
    let arrived = scope.target.map_or(&none, |t| t.1);
    let all = scope.target.map(|t| places::of(t.0)).unwrap_or_default();
    let left_out = |p: &str| arrived.left_out.iter().any(|l| l == p);
    let steps_of = |p: &'_ str| -> Vec<String> { p.split('.').map(String::from).collect() };
    let free: Vec<&Place> = (all.iter())
        .filter(|p| p.from.is_empty() && !left_out(&p.path))
        .filter(|p| !["law", "turn"].contains(&p.kind))
        .collect();
    let (mut wrong, mut out, mut many) = (Vec::new(), BTreeMap::new(), Vec::new());
    for (path, v) in said {
        let one = match path.contains('*') {
            true => {
                let steps: Vec<&str> = path.split('.').collect();
                let fits = |p: &&Place| {
                    let of = steps_of(&p.path);
                    has(&steps, &of.iter().map(String::as_str).collect::<Vec<_>>())
                };
                match (all.iter().any(|p| fits(&p)), free.iter().any(fits)) {
                    (false, _) => Err(nowhere(path, scope)),
                    (true, false) => Err(Wrong::new(
                        "value_left_out",
                        path,
                        "Không chỗ nào ở đây do ai chọn: các chỗ này bị bỏ trống nên lấy giá trị quen dùng, hoặc suy ra từ chỗ khác theo luật của định dạng.",
                        "Bỏ dòng này. Muốn nói về một chỗ như vậy thì gửi hẳn giá trị của nó và gọi đúng tên nó.",
                    )),
                    _ => Ok(None),
                }
            }
            false if left_out(path) => Err(Wrong::new(
                "value_left_out",
                path,
                "Chỗ này bị bỏ trống trong đường gửi lên, nên CAD3D lấy giá trị quen dùng và ghi là mặc định.",
                "Có người đưa ra giá trị này thì ghi hẳn nó vào target. Không thì bỏ dòng khai này.",
            )),
            false => {
                let place = all.iter().any(|p| p.path == *path);
                let whole = scope.target.is_some() && path == TARGET;
                let id = match place || whole {
                    true => kept_as(path),
                    false => (scope.known)(path),
                };
                id.map(Some).ok_or_else(|| nowhere(path, scope))
            }
        };
        let id = match one {
            Ok(id) => id,
            Err(w) => {
                wrong.push(w);
                continue;
            }
        };
        match read(path, v, &all, scope) {
            Err(w) => wrong.push(w),
            Ok((says, words)) => match id {
                Some(id) => drop(out.insert(id.clone(), Claim { id, says, words })),
                None => many.push(Many {
                    path,
                    steps: path.split('.').collect(),
                    says,
                    words,
                }),
            },
        }
    }
    let mut told = BTreeSet::new();
    for p in free {
        let id = kept_as(&p.path).expect("a place of a target");
        if out.contains_key(&id) {
            continue;
        }
        let steps = steps_of(&p.path);
        let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
        let fits: Vec<&Many> = many.iter().filter(|m| has(&m.steps, &steps)).collect();
        // Those that have no narrower one beside them.
        let narrower = |a: &Many, b: &Many| has(&b.steps, &a.steps) && !has(&a.steps, &b.steps);
        let is_least = |m: &&&Many| !fits.iter().any(|o| narrower(o, m));
        let least: Vec<&&Many> = fits.iter().filter(is_least).collect();
        let Some(first) = least.first() else { continue };
        let other = |m: &&&&Many| (&m.says, &m.words) != (&first.says, &first.words);
        if let Some(m) = least.iter().find(other) {
            if told.insert((first.path, m.path)) {
                let reason = format!(
                    "“{}” và “{}” nói khác nhau về {}, và không dòng nào hẹp hơn dòng kia.",
                    first.path, m.path, p.path
                );
                let fix = format!("Thêm một dòng gọi đúng tên “{}”.", p.path);
                wrong.push(Wrong::new("source_clash", m.path, reason, fix));
            }
            continue;
        }
        let (says, words) = (first.says.clone(), first.words.clone());
        out.insert(id.clone(), Claim { id, says, words });
    }
    if wrong.is_empty() {
        Ok(out.into_values().collect())
    } else {
        Err(wrong)
    }
}

/// That there is no figure at `path`, with what there is beside it.
fn nowhere(path: &str, scope: &Scope) -> Wrong {
    let what = match path.starts_with(PREFIX) {
        true => "chỗ",
        false => "tham số",
    };
    let reason = format!("Không có {what} nào ở “{}”.", one_line(path));
    let remedy = match scope.target {
        Some((t, _)) if path.starts_with(PREFIX) => {
            let ids: Vec<&str> = t.segments.iter().map(|s| s.id.as_str()).collect();
            let more = match ids.len() > NAMED {
                true => format!(" và {} đoạn nữa", ids.len() - NAMED),
                false => String::new(),
            };
            let ids = ids[..ids.len().min(NAMED)].join(", ");
            format!(
                "Các đoạn có: {ids}{more}. Mỗi đoạn có kind, xy, z, to. Ngoài ra có target.start.angle, .xy, .z, target.levels.drawing, .clear, target.tolerance.TÊN. Dấu * đứng thay cho một bậc."
            )
        }
        _ => scope.remedy.to_string(),
    };
    Wrong::new("no_such_parameter", path, reason, remedy)
}

/// What one place of a target may be made of, each with what it is called to the user: a user gives
/// the size of a figure, and where it lies is chosen for them, and both are in the same numbers.
pub const COMPONENTS: [(&str, &str); 5] = [
    ("size", "kích thước"),
    ("shape", "hình dạng"),
    ("origin", "gốc đặt"),
    ("direction", "hướng"),
    ("level", "mức cao"),
];
/// What the one who gave a component is called in the words that are kept.
const GIVERS: [(By, &str); 2] = [(By::User, "người dùng"), (By::Agent, "AI")];
/// Between two components in the words that are kept, and so in the words of none.
const BETWEEN: &str = "; ";

/// The components that `words` tell apart, as [`mixed`] wrote them: which, who gave it, in which
/// words. None where they are plain words.
pub fn components(words: &str) -> Option<Vec<(&'static str, By, &str)>> {
    let mut out = Vec::new();
    for part in words.split(BETWEEN) {
        let (head, rest) = part.split_once("] ")?;
        let (what, who) = head.split_once(" [")?;
        let (id, _) = COMPONENTS.iter().find(|c| c.1 == what)?;
        let (by, _) = GIVERS.iter().find(|g| g.1 == who)?;
        out.push((*id, *by, rest));
    }
    (out.len() > 1).then_some(out)
}

/// Whether `words` say of a component that the agent chose it, whatever else is in them.
fn tells_of_agent(words: &str) -> bool {
    let agent = GIVERS
        .iter()
        .find(|g| g.0 == By::Agent)
        .expect("one of the two")
        .1;
    let told = |c: &(&str, &str)| words.contains(&format!("{} [{agent}]", c.1));
    COMPONENTS.iter().any(told)
}

/// A place whose numbers more than one gave: `{by: "mixed", parts: {size: {by, evidence}, …}}`. It is
/// kept as the agent's, for as a whole it is not what the user gave, with words that name the giver
/// of each component. So the form of what is kept is the one there was, and no reader can take the
/// whole of it for the user's.
fn mixed(path: &str, v: &Value) -> Result<(Says, String), Wrong> {
    let no = |reason: String, remedy: &str| Err(Wrong::new("bad_source", path, reason, remedy));
    const FORM: &str = "Ví dụ: {\"by\": \"mixed\", \"parts\": {\"size\": {\"by\": \"user\", \"evidence\": \"rộng 8 mm\"}, \"origin\": {\"by\": \"agent\", \"evidence\": \"đặt giữa bàn\"}}}.";
    let known = |k: &&String| !["by", "parts"].contains(&k.as_str());
    if let Some(k) = v.as_object().into_iter().flat_map(|o| o.keys()).find(known) {
        return no(
            format!("Nguồn mixed không có trường “{}”.", one_line(k)),
            FORM,
        );
    }
    let Some(parts) = v["parts"].as_object().filter(|p| p.len() > 1) else {
        return no(
            "Nguồn mixed cần “parts” với ít nhất hai thành phần.".into(),
            FORM,
        );
    };
    let names = COMPONENTS.map(|c| c.0);
    if let Some(k) = parts.keys().find(|k| !names.contains(&k.as_str())) {
        let m = format!("Không có thành phần “{}”.", one_line(k));
        return no(
            m,
            "Thành phần là một trong: size, shape, origin, direction, level.",
        );
    }
    let mut told = Vec::new();
    let mut givers = BTreeSet::new();
    for (id, called) in COMPONENTS {
        let Some(p) = parts.get(id) else { continue };
        let by = p.get("by").map(By::deserialize);
        let words = p.get("evidence").and_then(Value::as_str).map(one_line);
        let more = p.as_object().is_some_and(|o| o.len() == 2);
        let (Some(Ok(by)), Some(words), true) = (by, words, more) else {
            let m = format!(
                "Thành phần “{id}” phải có đúng by là user hoặc agent, và evidence bằng lời."
            );
            return no(m, FORM);
        };
        if words.is_empty() || words.contains(BETWEEN.trim()) || words.contains(['[', ']']) {
            let m = format!("Lời của thành phần “{id}” đang trống hoặc có dấu ; [ ].");
            return no(
                m,
                "Viết lại không có các dấu đó: chúng ngăn các thành phần với nhau.",
            );
        }
        let who = GIVERS.iter().find(|g| g.0 == by).expect("one of the two").1;
        givers.insert(who);
        told.push(format!("{called} [{who}] {words}"));
    }
    if givers.len() < 2 {
        return no(
            "Mọi thành phần đều do cùng một bên đưa ra, nên không phải mixed.".into(),
            "Khai thẳng by là user hoặc agent.",
        );
    }
    Ok((Says::By(By::Agent), told.join(BETWEEN)))
}

/// Who gave the figure at `path` by `v`, and the words that say so.
fn read(path: &str, v: &Value, all: &[Place], scope: &Scope) -> Result<(Says, String), Wrong> {
    let no = |code, reason: String, remedy: &str| Err(Wrong::new(code, path, reason, remedy));
    if v.get("by").is_some_and(|by| by == "mixed") {
        let (says, words) = mixed(path, v)?;
        return fit(path, &words).map(|()| (says, words));
    }
    let of_target = path.starts_with(PREFIX);
    let derived = v.get("by").is_some_and(|by| by == "derived");
    let by = v.get("by").map(By::deserialize);
    let mut fields = v.as_object().into_iter().flatten().map(|(k, _)| k);
    let strange = |k: &&String| {
        let known = ["by", "evidence"].contains(&k.as_str());
        !known && !(derived && k.as_str() == "from")
    };
    if !derived && !matches!(by, Some(Ok(_))) {
        return no(
            "bad_source",
            "“by” phải là user, agent, derived hoặc mixed.".into(),
            "Không rõ ai đưa ra thì bỏ hẳn dòng này: để trống nghĩa là chưa rõ. Mặc định thì máy chủ tự ghi.",
        );
    }
    if let Some(k) = fields.find(strange) {
        return no(
            "bad_source",
            format!("Không có trường “{}”.", one_line(k)),
            "Mỗi dòng chỉ có by và evidence, thêm from khi by là derived.",
        );
    }
    let says = match by {
        Some(Ok(by)) => Says::By(by),
        _ if !of_target => {
            return no(
                "bad_source",
                "Chỉ một chỗ của target mới khai được là derived.".into(),
                "Tham số suy ra từ tham số khác thì viết hẳn thành biểu thức. Còn không, khai user hoặc agent.",
            );
        }
        _ => Says::From(from(path, v, all, scope)?),
    };
    let words = match v.get("evidence") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => one_line(s),
        Some(_) => {
            return no(
                "bad_source",
                "“evidence” phải là lời, không phải thứ khác.".into(),
                "Viết bằng lời người dùng đã nói số này ở đâu. Chứng cứ gõ trên trang chỉ máy chủ tự ghi.",
            );
        }
    };
    fit(path, &words)?;
    if says == Says::By(By::User) && tells_of_agent(&words) {
        return no(
            "bad_source",
            "Lời này nói có thành phần do AI chọn, nên cả chỗ không phải do người dùng đưa ra."
                .into(),
            "Khai by là mixed với parts cho từng thành phần.",
        );
    }
    Ok((says, words))
}

/// Holds `words` to what may be kept.
fn fit(path: &str, words: &str) -> Result<(), Wrong> {
    let no = |code, reason: String, remedy: &str| Err(Wrong::new(code, path, reason, remedy));
    let long = words.chars().count();
    if long == 0 {
        return no(
            "evidence_required",
            "Khai nguồn mà không có chứng cứ.".into(),
            "Ghi bằng lời vào evidence số này được đưa ra ở đâu, hoặc bỏ dòng này: để trống nghĩa là chưa rõ.",
        );
    }
    if long > MAX_WORDS {
        return no(
            "evidence_too_long",
            format!("Chứng cứ dài {long} ký tự, tối đa {MAX_WORDS}."),
            "Rút lại còn chỗ đã đưa ra số này.",
        );
    }
    if let Some(what) = sensitive(words) {
        return no(
            "evidence_sensitive",
            format!("Chứng cứ có vẻ chứa {what}. Lời này đi nguyên vào gói giao cho người khác."),
            "Viết lại không kèm tên người, địa chỉ, đường dẫn riêng, mật khẩu hay token.",
        );
    }
    Ok(())
}

/// The places a figure is said to follow from.
fn from(path: &str, v: &Value, all: &[Place], scope: &Scope) -> Result<Vec<String>, Wrong> {
    let list = v.get("from").and_then(Value::as_array);
    let list = list.filter(|l| (1..=MAX_FROM).contains(&l.len()));
    let list: Option<Vec<&str>> = list.and_then(|l| l.iter().map(Value::as_str).collect());
    let Some(list) = list else {
        let reason = format!("“from” phải là danh sách từ 1 đến {MAX_FROM} chỗ.");
        let fix = "Ví dụ from: [\"target.start.xy\"]. Không rõ suy ra từ đâu thì khai agent.";
        return Err(Wrong::new("bad_source", path, reason, fix));
    };
    let there = |p: &&str| {
        all.iter().any(|a| a.path == **p)
            || (p.starts_with("parameters.") && (scope.known)(p).is_some())
    };
    if let Some(gone) = list.iter().find(|p| !there(p)) {
        return Err(Wrong {
            path: format!("sources.{path}.from"),
            ..nowhere(gone, scope)
        });
    }
    let one: BTreeSet<&str> = list.into_iter().collect();
    Ok(one.into_iter().map(String::from).collect())
}

/// What `words` look as if they had in them that has no place in a file that is given to others.
/// That it finds everything is not promised.
fn sensitive(words: &str) -> Option<&'static str> {
    let low = words.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| low.contains(w));
    let mail = |w: &str| {
        let Some((who, at)) = w.split_once('@') else {
            return false;
        };
        let end = at.rsplit_once('.');
        !who.is_empty()
            && end.is_some_and(|(host, top)| {
                !host.is_empty() && top.chars().take_while(|c| c.is_alphabetic()).count() >= 2
            })
    };
    if low.split_whitespace().any(mail) {
        return Some("một địa chỉ thư");
    }
    let folders = [
        "/home/",
        "/users/",
        "/root/",
        ":\\users\\",
        "file://",
        "%userprofile%",
        "%appdata%",
        "%localappdata%",
    ];
    if has(&folders) || low.contains("~/") {
        return Some("đường dẫn tới thư mục riêng của một người");
    }
    let words = low.split(|c: char| c.is_whitespace() || "\"'“”,;()[]{}<>".contains(c));
    let keys = [
        "sk-",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "xoxb-",
        "xoxp-",
        "akia",
        "eyj",
    ];
    let of_key = |w: &str| keys.iter().any(|k| w.starts_with(k)) && w.chars().count() >= 16;
    // A long run of letters and figures that says nothing. The code of a file or of a commit is one
    // too, and gives nothing away.
    let code = |w: &str| [40, 64].contains(&w.len()) && w.bytes().all(|b| b.is_ascii_hexdigit());
    let run = |w: &str| {
        let of = |b: u8| b.is_ascii_alphanumeric() || b"_-+/=.".contains(&b);
        w.len() >= 32
            && w.bytes().all(of)
            && w.bytes().any(|b| b.is_ascii_digit())
            && w.bytes().any(|b| b.is_ascii_alphabetic())
            && !w.starts_with(PREFIX)
            && !code(w)
    };
    let told = [
        "password=",
        "password:",
        "passwd",
        "mật khẩu:",
        "mật khẩu là",
        "bearer ",
        "api_key",
        "api key:",
        "token:",
        "token=",
        "secret=",
        "secret:",
    ];
    let bare = |w: &str| of_key(w) || run(w);
    let mut words = words;
    (has(&told) || words.any(bare)).then_some("mật khẩu hoặc token")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_stands_for_a_step_and_at_the_end_for_all_that_come() {
        let at = |p: &'static str| p.split('.').collect::<Vec<_>>();
        let has = |a, b| has(&at(a), &at(b));
        assert!(has("target.*", "target.segments.s1.to"));
        assert!(has("target.segments.*.to", "target.segments.s1.to"));
        assert!(!has("target.segments.*.to", "target.segments.s1.z"));
        assert!(!has("target.segments.*", "target.segments"));
        assert!(!has("target.segments.*.to", "target.segments.to"));
        assert!(!has("target.law", "target.law.x"));
        // The narrower lies within the wider, and not the other way round.
        assert!(has("target.segments.*.to", "target.segments.s1.to"));
        assert!(has("target.*", "target.segments.*.to"));
        assert!(!has("target.segments.*.to", "target.*"));
        assert!(!has("target.segments.s1.*", "target.segments.*.to"));
        assert!(!has("target.segments.*.to", "target.segments.s1.*"));
    }

    #[test]
    fn a_place_that_two_gave_is_never_the_users_as_a_whole() {
        let read = |v: Value| {
            let scope = Scope {
                known: &|_| None,
                target: None,
                remedy: "",
            };
            read("target.segments.ab.xy", &v, &[], &scope)
        };
        let part = |by: &str, words: &str| serde_json::json!({ "by": by, "evidence": words });
        let of = |parts: Value| read(serde_json::json!({ "by": "mixed", "parts": parts }));
        let (says, words) = of(serde_json::json!({
            "origin": part("agent", "giữa bàn"), "size": part("user", "rộng 8 mm, theo đề"),
        }))
        .expect("two givers");
        assert_eq!(says, Says::By(By::Agent));
        assert_eq!(
            words,
            "kích thước [người dùng] rộng 8 mm, theo đề; gốc đặt [AI] giữa bàn"
        );
        let apart = components(&words).expect("they are told apart");
        assert_eq!(
            apart,
            [
                ("size", By::User, "rộng 8 mm, theo đề"),
                ("origin", By::Agent, "giữa bàn")
            ]
        );
        // The same words said to be all the user's are not taken.
        for more in ["", "; hết", " và hết"] {
            let words = format!("{words}{more}");
            let all = read(part("user", &words)).expect_err("a part is the agent's");
            assert_eq!(all.code, "bad_source", "{more}");
        }
        assert!(read(part("user", "kích thước rộng 8 mm; AI vẽ lại")).is_ok());
        assert!(read(part("agent", &words)).is_ok());
        assert_eq!(components("điểm B; tới 30 độ"), None);
        for (parts, why) in [
            (
                serde_json::json!({ "size": part("user", "8 mm") }),
                "one alone",
            ),
            (
                serde_json::json!({ "size": part("user", "8"), "origin": part("user", "0") }),
                "one giver",
            ),
            (
                serde_json::json!({ "size": part("user", "8; gốc đặt [người dùng] 0"), "origin": part("agent", "0") }),
                "words that make a component",
            ),
            (
                serde_json::json!({ "size": part("user", "8"), "colour": part("agent", "0") }),
                "no such component",
            ),
            (
                serde_json::json!({ "size": part("user", ""), "origin": part("agent", "0") }),
                "no words",
            ),
        ] {
            assert_eq!(of(parts).expect_err(why).code, "bad_source", "{why}");
        }
        let long = "x".repeat(MAX_WORDS);
        let too =
            of(serde_json::json!({ "size": part("user", &long), "origin": part("agent", "0") }));
        assert_eq!(too.expect_err("too long").code, "evidence_too_long");
    }

    #[test]
    fn words_that_would_give_somebody_away_are_found() {
        for bad in [
            "thư của ai.do@example.com ngày 3",
            "bản vẽ ở /home/ten/ve.dxf",
            "C:\\Users\\Ten\\ve.dxf",
            "mật khẩu: 1234",
            "token=abc",
            "khóa ghp_0123456789abcdefghij",
            "dùng Zm9vYmFyMTIzNDU2Nzg5MGFiY2RlZg12",
        ] {
            assert!(sensitive(bad).is_some(), "{bad}");
        }
        for good in [
            "điểm B(-2; 2)",
            "đề bài vòng 10, bảng đường mục tiêu của bàn 1",
            "theo target.segments.nhac_C_rat_dai_1234567890.z",
            "tệp có mã 9452913f9c4bbc03bb490adb23fdddde02e9319b4fa02144ed65b494435aefa2",
            "tốc độ 1 m/s @ 24 V",
            "users nói 5 mm",
        ] {
            assert_eq!(sensitive(good), None, "{good}");
        }
    }
}
