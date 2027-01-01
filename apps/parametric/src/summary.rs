//! A proof in short, for whoever reads the answer to a question: `hsa.path-summary/v1`. It is worked
//! out of what [`crate::proof`] found and says nothing of its own, and it goes into no file of a
//! package. For each figure it tells apart what was found at the angles that were looked at, with its
//! angle, from what is proved of all angles, which has none; and a limit that is broken at an angle
//! from one that nothing breaks and that the proof has no room to show. For each segment it has the
//! least, the most and the farthest off, so that nobody has to ask for thousands of angles for them.

use kinematics::solve::SOLVED_MM;
use serde_json::{Value, json};

use crate::conclusion::Status;
use crate::expr::said;
use crate::proof::{Checked, Found, What, across};
use crate::target::{Segment, Target};
use crate::walk::{Of, Table};

pub const SCHEMA: &str = "hsa.path-summary/v1";
/// The layers that the status of a proof is made of, in ideal geometry. The others need a trace of
/// the drive.
pub const COUNTED: [&str; 4] = ["freedom", "nominal", "contact", "clearance"];
/// What stands in each row of `segments`.
pub const COLUMNS: [&str; 14] = [
    "id", "kind", "from", "to", "stands", "xyOffMm", "xyOffAt", "zOffMm", "zOffAt", "zLeastMm",
    "zLeastAt", "zMostMm", "zMostAt", "open",
];

/// How a figure stands to its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// Within it, and proved so of every angle where that takes a proof.
    Held,
    /// There is an angle at which it is not.
    Broken,
    /// Within it wherever it was looked at. The proof of what lies between lacks room.
    Unproved,
    /// Nothing was looked at that it could be said of.
    Unchecked,
    /// The way has no segment of the kind it is about.
    None,
}

impl Stands {
    pub fn name(self) -> &'static str {
        match self {
            Stands::Held => "held",
            Stands::Broken => "broken",
            Stands::Unproved => "unproved",
            Stands::Unchecked => "unchecked",
            Stands::None => "none",
        }
    }

    fn of(what: What, found: Option<f64>, proved: Option<f64>, limit: f64, whole: bool) -> Stands {
        let keeps = |mm: f64| what.keeps(mm, limit);
        match found {
            None => Stands::Unchecked,
            Some(mm) if !keeps(mm) => Stands::Broken,
            _ if !whole || (what.is_bounded() && !proved.is_some_and(keeps)) => Stands::Unproved,
            _ => Stands::Held,
        }
    }
}

/// How far `mm` is within `limit`. Below 0 it is beyond it.
fn room(what: What, mm: f64, limit: f64) -> f64 {
    match what {
        What::ZClear => mm - limit,
        _ => limit - mm,
    }
}

/// `mm` and `limit` for people, with as many digits as it takes to tell them apart.
pub fn told_apart(mm: f64, limit: f64) -> (String, String) {
    let (a, b) = (said(mm), said(limit));
    if a != b || mm == limit {
        return (a, b);
    }
    let long = |digits: usize| [mm, limit].map(|v| trimmed(&format!("{v:.digits$}")));
    let apart = (7..=17).map(long).find(|two| two[0] != two[1]);
    let [a, b] = apart.unwrap_or_else(|| [mm, limit].map(|v| trimmed(&v.to_string())));
    (a, b)
}

/// A number as people here write it, without the zeros at its end.
fn trimmed(n: &str) -> String {
    let n = match n.contains('.') {
        true => n.trim_end_matches('0').trim_end_matches('.'),
        false => n,
    };
    n.replace('.', ",")
}

/// A distance of any size to four figures: how much is left may be a millionth of a millimetre.
fn small(mm: f64) -> String {
    if mm == 0.0 || !mm.is_finite() {
        return said(mm);
    }
    let digits = (3 - mm.abs().log10().floor() as i32).clamp(0, 20) as usize;
    trimmed(&format!("{mm:.digits$}"))
}

/// The least or the most of something, and the first angle that has it.
#[derive(Clone, Copy)]
struct Peak(f64, f64);

impl Peak {
    fn over(rows: &[(f64, f64)], better: fn(f64, f64) -> bool) -> Option<Peak> {
        let mut all = rows.iter().copied();
        let first = all.next()?;
        let (angle, mm) = all.fold(first, |a, b| if better(b.1, a.1) { b } else { a });
        Some(Peak(mm, angle))
    }
}

fn less(a: f64, b: f64) -> bool {
    a < b
}

fn more(a: f64, b: f64) -> bool {
    a > b
}

/// What was found in one segment.
struct Part<'a> {
    s: &'a Segment,
    xy: Option<Peak>,
    z: Option<Peak>,
    least: Option<Peak>,
    most: Option<Peak>,
    /// The checks that are about this kind of segment, and how each stands here.
    checks: Vec<(What, Stands)>,
}

impl Part<'_> {
    fn stands(&self) -> Stands {
        let any = |s: Stands| self.checks.iter().any(|c| c.1 == s);
        [Stands::Broken, Stands::Unchecked, Stands::Unproved]
            .into_iter()
            .find(|s| any(*s))
            .unwrap_or(Stands::Held)
    }

    fn row(&self) -> Value {
        let two = |p: Option<Peak>| match p {
            Some(Peak(mm, angle)) => [json!(mm), json!(angle)],
            None => [Value::Null, Value::Null],
        };
        let open = self.checks.iter().filter(|c| c.1 != Stands::Held);
        let open: Vec<&str> = open.map(|c| c.0.name()).collect();
        let mut row = vec![
            json!(self.s.id),
            json!(self.s.kind.name()),
            json!(self.s.from),
            json!(self.s.to),
            json!(self.stands().name()),
        ];
        row.extend(
            [self.xy, self.z, self.least, self.most]
                .into_iter()
                .flat_map(two),
        );
        row.push(json!(open));
        Value::Array(row)
    }
}

impl Checked {
    /// Each segment with what the table has of it.
    fn parts<'a>(&'a self, t: &'a Target) -> Vec<Part<'a>> {
        let rows = self.table.as_ref().and_then(|t| Table::read(t).ok());
        let rows = rows.map(|t| t.rows).unwrap_or_default();
        // The angle, where the tool is, and how far that is from where it is wanted.
        type Row = (f64, [f64; 3], [f64; 3]);
        let mut all: Vec<Vec<Row>> = vec![Vec::new(); t.segments.len()];
        for r in rows.iter().filter(|r| r.of != Of::Turn) {
            let w = t.at(r.angle);
            let off = [0, 1, 2].map(|k| r.at[k] - w.at[k]);
            all[w.segment].push((r.angle, r.at, off));
        }
        let whole = self.is_whole();
        let part = |(k, s): (usize, &'a Segment)| {
            let mut rows = std::mem::take(&mut all[k]);
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            let of = |f: &dyn Fn([f64; 3], [f64; 3]) -> f64| -> Vec<(f64, f64)> {
                rows.iter().map(|r| (r.0, f(r.1, r.2))).collect()
            };
            let xy = Peak::over(&of(&|_, off| across(off)), more);
            let z = Peak::over(&of(&|_, off| off[2].abs()), more);
            let level = Peak::over(&of(&|at, _| (at[2] - t.drawing).abs()), more);
            let least = Peak::over(&of(&|at, _| at[2]), less);
            let most = Peak::over(&of(&|at, _| at[2]), more);
            let proved = |w: What| {
                let own = self.bounds.by_segment.get(k)?.iter().find(|h| h.0 == w)?;
                let open = self.bounds.open.iter().any(|o| o.0 < s.to && o.1 > s.from);
                (!open).then_some(own.1)
            };
            let checks = [
                (What::XyMax, xy),
                (What::ZMax, z),
                (What::ZDrawing, level),
                (What::ZClear, least),
                (What::XyLifting, xy),
            ];
            let checks = checks
                .into_iter()
                .filter(|c| c.0.is_of(s.kind))
                .map(|(w, p)| {
                    (
                        w,
                        Stands::of(w, p.map(|p| p.0), proved(w), w.limit(t), whole),
                    )
                });
            Part {
                s,
                xy,
                z,
                least,
                most,
                checks: checks.collect(),
            }
        };
        t.segments.iter().enumerate().map(part).collect()
    }

    fn is_whole(&self) -> bool {
        self.judged.as_ref().is_some_and(|j| j.missing.is_empty())
    }

    /// The figures of the way and how each stands to its limit. `status` is that of the proof, with
    /// what is known of a scan. None without a target.
    pub fn summary(&self, status: &Value) -> Option<Value> {
        let t = self.target.as_ref()?;
        let parts = self.parts(t);
        let none = |what: What| Found {
            what,
            limit: what.limit(t),
            worst: None,
            at: None,
        };
        let found = |what: What| {
            let j = self.judged.as_ref();
            let f = j.and_then(|j| j.found.iter().find(|f| f.what == what));
            f.copied().unwrap_or_else(|| none(what))
        };
        let checks: Vec<Value> = What::ALL
            .into_iter()
            .map(|w| self.check(t, &found(w), &parts))
            .collect();
        let of = |s: Stands| -> Vec<&Value> {
            let all = checks.iter().filter(|c| c["stands"] == s.name());
            all.map(|c| &c["check"]).collect()
        };
        Some(json!({
            "schema": SCHEMA,
            "status": status,
            "statusOf": COUNTED,
            "broken": of(Stands::Broken),
            "unproved": of(Stands::Unproved),
            "unchecked": of(Stands::Unchecked),
            "checks": checks,
            "segments": {
                "columns": COLUMNS,
                "rows": parts.iter().map(Part::row).collect::<Vec<_>>(),
            },
            "solvedMm": SOLVED_MM,
        }))
    }

    fn check(&self, t: &Target, f: &Found, parts: &[Part]) -> Value {
        let (what, limit) = (f.what, f.limit);
        let due = t.segments.iter().any(|s| what.is_of(s.kind));
        let proved = self.bounds.of(what).filter(|_| f.worst.is_some());
        let stands = match f.worst {
            None if !due => Stands::None,
            _ => Stands::of(what, f.worst, proved, limit, self.is_whole()),
        };
        let of = |p: &&Part| p.checks.contains(&(what, stands));
        let open = matches!(
            stands,
            Stands::Broken | Stands::Unproved | Stands::Unchecked
        );
        let of: Vec<&str> = (parts.iter().filter(of).filter(|_| open))
            .map(|p| p.s.id.as_str())
            .collect();
        let mut out = json!({
            "check": what.name(),
            "stands": stands.name(),
            "bound": if what == What::ZClear { "least" } else { "most" },
            "limitMm": limit,
            "foundMm": f.worst,
            "roomMm": f.worst.map(|mm| room(what, mm, limit)),
            "at": f.at.map(|a| a.angle),
            "segment": f.at.map(|a| &t.segments[a.segment].id),
        });
        if what.is_bounded() {
            out["provedMm"] = json!(proved);
            out["provedRoomMm"] = json!(proved.map(|mm| room(what, mm, limit)));
        }
        if open {
            out["segments"] = json!(of);
            out["says"] = json!(self.words(t, f, stands, proved));
        }
        out
    }

    /// What there is to say of a figure that does not hold, and what to do.
    fn words(&self, t: &Target, f: &Found, stands: Stands, proved: Option<f64>) -> String {
        let what = f.what;
        let name = what.says();
        let mut rest = name.chars();
        let first: String = rest
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        let name = first + rest.as_str();
        let Some(mm) = f.worst else {
            return format!("{name}: chưa có góc nào để xét.");
        };
        let least = what == What::ZClear;
        let (is, limit) = told_apart(mm, f.limit);
        let place = f.at.map_or(String::new(), |a| {
            let id = &t.segments[a.segment].id;
            format!(" ở {}° (đoạn {id})", said(a.angle))
        });
        let kind = if least {
            "mức phải giữ"
        } else {
            "giới hạn"
        };
        let first = format!("{name} là {is} mm{place}, {kind} {limit} mm");
        match stands {
            Stands::Broken => format!(
                "{first}: vi phạm, thiếu {} mm. Đây là phản ví dụ ở một góc có thật, không phải do chứng minh thiếu biên.",
                small(-room(what, mm, f.limit))
            ),
            _ => {
                let Some(p) = proved else {
                    return format!(
                        "{first}. Không góc nào đã xét vi phạm, nhưng còn khoảng góc chưa chứng minh được."
                    );
                };
                let needs = room(what, mm, f.limit) - room(what, p, f.limit);
                let equal = if mm == f.limit { ", đúng bằng" } else { "" };
                let remedy = if least {
                    "Giữ nguyên levels.clear: nâng z của điểm đầu và của các đoạn đi trên cao thêm quá mức đó rồi tổng hợp lại. Chỉ người dùng mới được đổi mức."
                } else {
                    "Không nới dung sai: tổng hợp lại với giới hạn khác, hoặc báo người dùng là chưa kết luận được."
                };
                format!(
                    "{first}{equal}. Không góc nào đã xét vi phạm. Phép chứng minh cho khoảng giữa các góc cần dư chừng {} mm mà ở đây chỉ dư {} mm, nên chưa kết luận: không phải đạt, cũng không phải vi phạm. {remedy}",
                    small(needs),
                    small(room(what, mm, f.limit))
                )
            }
        }
    }

    /// Whether `status` of a check and what is said of it here are the same thing.
    pub fn agrees(status: Status, stands: Stands) -> bool {
        matches!(
            (status, stands),
            (Status::Pass, Stands::Held)
                | (Status::Fail, Stands::Broken)
                | (Status::Inconclusive, Stands::Unproved)
                | (Status::Blocked, Stands::Unchecked | Stands::None)
        )
    }
}
