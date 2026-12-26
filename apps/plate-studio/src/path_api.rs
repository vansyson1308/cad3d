//! What the page and other programs may ask of the way of a tool: to be given a mechanism that takes
//! it along a target, and where a mechanism that is there really takes it. The first only puts
//! something forward, a project or a proposal like any other. The second writes nothing: what it
//! answers is worked out from the solids and the joints and only then held to the target.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use parametric::handed;
use parametric::places;
use parametric::problem::Problem;
use parametric::proof::{self, Checked, Grid, MAX_ASKED, MAX_GRID, NoCheck, Round};
use parametric::review::Examined;
use parametric::summary;
use parametric::target::{self, Target};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use synthesis::{BUDGET, Limits, Made, Refused, synthesize};

use crate::agent::Program;
use crate::approve::Visit;
use crate::claims::{self, Claim, Claims, Says, Scope};
use crate::model_api::{Begun, Found, ProposeBody, not_sources, with_problems};
use crate::project::one_line;
use crate::server::{Answered, App, Refusal, Reply, parse, refuse};
use crate::sources::{self, By};

/// The largest target that is taken, bytes as it is sent.
pub const MAX_TARGET: usize = 65_536;
/// How many ways are remembered. Each is held by the code of its content.
const REMEMBERED: usize = 6;
/// What the figures of a mechanism that nobody gave are said to come from.
const CHOSE: &str = "Bộ tổng hợp của Plate Studio";

/// What a program can know of all this before it asks.
pub fn limits() -> Value {
    json!({
        "target": target::SCHEMA,
        "proof": proof::SCHEMA,
        "summary": summary::SCHEMA,
        "tools": ["cad_path_synthesize", "cad_path_check"],
        "limits": {
            "targetBytes": MAX_TARGET,
            "anglesPerCheck": MAX_ASKED,
            "gridPerCheck": MAX_GRID,
            "target": target::limits(),
            "synthesis": synthesis::known(),
        },
        "assembly": handed::ASSEMBLY_SCHEMA,
        "packageFaults": handed::FAULTS.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect::<Map<_, _>>(),
    })
}

/// The ways of the contents asked about last. The same content always goes the same way.
#[derive(Default)]
pub struct Ways(Mutex<VecDeque<Arc<Checked>>>);

impl Ways {
    fn get(&self, content_hash: &str) -> Option<Arc<Checked>> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter().find(|w| w.content_hash == content_hash).cloned()
    }

    fn put(&self, w: &Arc<Checked>) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|k| k.content_hash != w.content_hash);
        all.push_back(Arc::clone(w));
        while all.len() > REMEMBERED {
            all.pop_front();
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SynthesizeBody {
    target: Value,
    /// Of a new project. Either this or `project`.
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    version: Option<u64>,
    #[serde(default)]
    limits: Value,
    #[serde(default)]
    budget: BudgetBody,
    /// Who gave the target and the limits, by `target` and `limits.NAME`.
    #[serde(default)]
    sources: BTreeMap<String, Value>,
    #[serde(default)]
    unlock: std::collections::BTreeSet<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct BudgetBody {
    candidates: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GridBody {
    #[serde(default)]
    from: f64,
    num: u32,
    den: u32,
    count: usize,
}

impl GridBody {
    fn read(&self) -> Result<Grid, Refusal> {
        if self.count == 0 || self.count > MAX_GRID {
            let m = format!(
                "grid.count là {}, phải từ 1 tới {MAX_GRID}. Chia thành nhiều lần hỏi bằng grid.from.",
                self.count
            );
            return Err(refuse(422, "limit_exceeded", m));
        }
        if self.num == 0 || self.den == 0 || !self.from.is_finite() {
            let m = "grid cần num và den từ 1 trở lên, và from là số hữu hạn: góc thứ k là from + k * num / den độ.";
            return Err(refuse(400, "badRequest", m));
        }
        let &GridBody {
            from,
            num,
            den,
            count,
        } = self;
        Ok(Grid {
            from,
            num,
            den,
            count,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct CheckBody {
    version: Option<u64>,
    content_hash: Option<String>,
    revision: Option<String>,
    proposal: Option<String>,
    /// Angles of any turn at which it is to be looked at besides.
    angles: Vec<f64>,
    /// Whether to tell where the tool is at each of them.
    tell: bool,
    /// Even angles, for whoever holds a drive to it: only where the tool is there.
    grid: Option<GridBody>,
    /// Whether to give both ways whole, for a picture of them. The page asks for it.
    drawn: bool,
    lane: Option<String>,
}

fn first(all: &[Problem]) -> String {
    all.first().map(ToString::to_string).unwrap_or_default()
}

fn no_target(all: &[Problem]) -> Refusal {
    let m = match all.len() {
        1 => first(all),
        n => format!("Mục tiêu có {n} chỗ sai. Chỗ đầu: {}", first(all)),
    };
    with_problems(422, "invalid_target", m, all)
}

fn no_limits(all: &[Problem]) -> Refusal {
    let m = match all.len() {
        1 => first(all),
        n => format!("Giới hạn có {n} chỗ sai. Chỗ đầu: {}", first(all)),
    };
    with_problems(422, "invalid_limits", m, all)
}

fn none_found(why: Refused) -> Refusal {
    match why {
        Refused::Infeasible(all) => {
            let m = format!(
                "Không cơ cấu nào của kiểu này giữ được mọi giới hạn, và điều đó đã được chứng minh. {}",
                first(&all)
            );
            with_problems(422, "path_infeasible", m, &all)
        }
        Refused::Exhausted {
            search,
            nearest,
            problem,
        } => Refusal {
            more: json!({ "problems": [problem], "search": search.told(), "nearest": nearest }),
            ..refuse(422, "search_exhausted", problem.to_string())
        },
    }
}

/// Who gave each figure of the mechanism `made`: the caller, where they said so, or the program that
/// chose it within what it was told. What is said of the target is of the target that was sent.
fn given(made: &Made, l: &Limits, said: &Claims) -> Claims {
    let of = |name: &str| {
        let found = said.iter().find(|c| c.id == name);
        found.map(|c| (c.says.clone(), c.words.clone()))
    };
    let chose = |words: String| (Says::By(By::Agent), format!("{CHOSE} {words}"));
    let one = |id: &str, (says, words): (Says, String)| Claim {
        id: id.into(),
        says,
        words,
    };
    let of_target = |c: &&Claim| c.id.starts_with(sources::KEPT_TARGET);
    let mut out: Claims = said.iter().filter(of_target).cloned().collect();
    let steepest = match l.pressure_angle.told {
        true => of("limits.pressureAngleDeg"),
        // Nobody chose it: it is what is taken where nothing was said.
        false => Some((Says::Usual, String::new())),
    };
    out.extend(steepest.map(|c| one("pressure_max", c)));
    let [least, most] = l.roller_radius.is;
    let roller = match of("limits.rollerRadiusMm").filter(|_| least == most) {
        Some(c) => c,
        None => chose(format!("chọn trong khoảng {least} đến {most} mm")),
    };
    out.push(one("roller_r", roller));
    for axis in ["x", "y", "z"] {
        let words = "đặt 0: pha đã nằm sẵn trong biên dạng cam";
        out.push(one(&format!("phase_{axis}"), chose(words.into())));
    }
    out.retain(|c| of_target(&c) || made.model.parameters.contains_key(&c.id));
    out
}

/// How high the target itself travels over the level it asks for. Without any room there, no proof can
/// show that the level is kept between the angles that are looked at.
fn travel(t: &Target) -> Value {
    let high = t.segments.iter().filter(|s| s.kind == target::Kind::Travel);
    let least = high.map(|s| s.at[2].min(s.start[2])).reduce(f64::min);
    least.map_or(
        Value::Null,
        |mm| json!({ "leastMm": mm, "clearMm": t.clear, "roomMm": mm - t.clear }),
    )
}

impl App {
    /// Looks for a mechanism that takes a tool along a target, and puts it forward: a new project,
    /// or a proposal in place of the whole model of one.
    pub(crate) fn synthesize_path(&self, body: &[u8], who: &Program, visit: &Visit) -> Answered {
        let b: SynthesizeBody = parse(body)?;
        let of = match (&b.name, &b.project, b.version) {
            (Some(name), None, None) => Ok(name),
            (None, Some(id), Some(version)) => Err((id, version)),
            _ => {
                let m = "Gửi name để tạo dự án mới, hoặc project và version để đề xuất cho dự án đang có.";
                return Err(refuse(400, "badRequest", m));
            }
        };
        if let Err((id, version)) = of {
            // Told before anything is looked for.
            self.store.models.seen(id, version)?;
        }
        let long = b.target.to_string().len();
        if long > MAX_TARGET {
            let m = format!("Mục tiêu dài {long} byte, tối đa {MAX_TARGET}.");
            let p = Problem::new("limit_exceeded", "target", m, "Bớt số đoạn hoặc tên dài.");
            return Err(no_target(&[p]));
        }
        let t = Target::alone(&b.target).map_err(|all| no_target(&all))?;
        let l = Limits::read(&b.limits).map_err(|all| no_limits(&all))?;
        let budget = b.budget.candidates.unwrap_or(BUDGET[0]);
        if !(1..=BUDGET[1]).contains(&budget) {
            let m = format!("Ngân sách {budget} phương án không dùng được.");
            let fix = format!("Từ 1 đến {}.", BUDGET[1]);
            let p = Problem::new("out_of_range", "budget.candidates", m, fix);
            return Err(no_limits(&[p]));
        }
        let sent = |path: &str| {
            let limit = path.strip_prefix("limits.");
            let there = limit.is_some_and(|k| b.limits.get(k).is_some_and(|v| !v.is_null()));
            there.then(|| path.to_string())
        };
        let arrived = places::arrived(&b.target, &t);
        let scope = Scope {
            known: &sent,
            target: Some((&t, &arrived)),
            remedy: "Chỉ khai nguồn cho target, cho từng chỗ của target như target.segments.ID.xy, và cho limits.TÊN của giới hạn có gửi kèm.",
        };
        let said = claims::claims_of(&b.sources, &scope).map_err(not_sources)?;
        let made = synthesize(&t, &l, budget).map_err(none_found)?;
        let claims = given(&made, &l, &said);
        let chosen = made.chosen.iter().map(|c| {
            let mut c = c.clone();
            if c["limitBy"] == "caller" {
                let name = format!("limits.{}", c["id"].as_str().unwrap_or_default());
                let known = said.iter().find(|s| s.id == name);
                let by = known.and_then(|c| match c.says {
                    Says::By(by) => Some((by, &c.words)),
                    _ => None,
                });
                c["source"] = by.map_or(json!({ "by": "unknown" }), |(by, words)| {
                    json!({ "by": by, "evidence": { "kind": "told", "words": words } })
                });
            }
            c
        });
        let more = json!({
            "status": "synthesized",
            "targetSha256": t.sha256(),
            "search": made.search.told(),
            "chosen": chosen.collect::<Vec<_>>(),
            "cams": made.cams,
            "assumptions": made.assumptions,
            "travel": travel(&t),
        });
        match of {
            Ok(name) => {
                let new = Begun {
                    name,
                    model: made.model,
                    claims,
                    arrived,
                };
                self.start_model(new, who, Some(("synthesis", more)))
            }
            Err((id, version)) => {
                let change = ProposeBody {
                    version,
                    model: Some(made.model.value()),
                    label: Some("Tổng hợp cơ cấu từ đường mục tiêu".into()),
                    unlock: b.unlock,
                    ..ProposeBody::default()
                };
                let found = Found {
                    told: more,
                    claims,
                    arrived,
                };
                self.proposed_model(id, change, Some(found), who, visit)
            }
        }
    }

    /// The way of what `e` was found of, worked out once.
    pub(crate) fn way_of_tool(
        &self,
        e: &Arc<Examined>,
        lane: Option<&str>,
    ) -> Result<Arc<Checked>, Refusal> {
        if let Some(w) = self.ways.get(&e.content_hash) {
            return Ok(w);
        }
        let of = Arc::clone(e);
        let found = self.kernel_within(lane, move |ctx| match proof::check(ctx, &of) {
            Err(NoCheck::Canceled) => Err(lightdock::build::Failure::Canceled),
            Err(NoCheck::Problem(p)) => Ok(Err(p)),
            Ok(c) => Ok(Ok(c)),
        })?;
        let w = found.map_err(|p| {
            let m = format!("Chưa giải được đường đi. {p}");
            with_problems(422, "motion_unsolved", m, &[*p])
        })?;
        let w = Arc::new(w);
        self.ways.put(&w);
        Ok(w)
    }

    /// Where the mechanism of a content really takes its tool, held to the target. Nothing is
    /// written, and what a scan of the solids found goes into it where there is one of this content.
    pub(crate) fn check_path(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: CheckBody = parse(body)?;
        if b.angles.len() > MAX_ASKED {
            let m = format!(
                "{} góc là quá nhiều cho một lần, tối đa {MAX_ASKED}. Chia thành nhiều lần hỏi.",
                b.angles.len()
            );
            return Err(refuse(422, "limit_exceeded", m));
        }
        if b.angles.iter().any(|a| !a.is_finite()) {
            return Err(refuse(400, "badRequest", "Góc phải là số hữu hạn."));
        }
        let grid = b.grid.as_ref().map(GridBody::read).transpose()?;
        let lane = b.lane.map(|l| format!("motion:{}", one_line(&l)));
        let lane = lane.or_else(|| who.lane());
        let a = self.asked_motion(
            id,
            (b.version, b.content_hash.as_deref()),
            (b.revision.as_deref(), b.proposal.as_deref()),
            lane.as_deref(),
        )?;
        let e = &a.examined;
        let Some(t) = &e.model.target else {
            let m = "Mô hình này không có mục tiêu: không có khối target để chấm.";
            return Err(refuse(422, "no_target", m));
        };
        let s = a.study();
        let whole = (s.plan.from, s.plan.to);
        let swept = self.scans.of(&a.file.id, e, whole);
        let swept = swept.and_then(|s| s.found());
        let of_scan = swept.as_ref().and_then(|s| s.way.clone());
        let way = match of_scan {
            Some(w) => w,
            None => self.way_of_tool(e, lane.as_deref())?,
        };
        let scan = swept.map_or(Value::Null, |s| s.whole_report());
        let revision = Some(a.of.as_str()).filter(|r| a.file.revision(r).is_some());
        let round = Round {
            project: &a.file.id,
            revision,
            ..Round::default()
        };
        let mut out = a.head();
        out["schema"] = json!(proof::SCHEMA);
        out["proof"] = json!(way.proof(&scan, &round));
        out["targetSha256"] = json!(t.sha256());
        out["summary"] = json!(way.summary(&out["proof"]["status"]));
        if let Some(g) = grid {
            let of = Arc::clone(e);
            let found = self.kernel_within(lane.as_deref(), move |ctx| {
                match proof::on_grid(ctx, &of, &g) {
                    Err(NoCheck::Canceled) => Err(lightdock::build::Failure::Canceled),
                    Err(NoCheck::Problem(p)) => Ok(Err(p)),
                    Ok(rows) => Ok(Ok(rows)),
                }
            })?;
            let rows = found.map_err(|p| with_problems(422, p.code, p.to_string(), &[*p]))?;
            out["atGrid"] = json!({
                "from": g.from, "num": g.num, "den": g.den, "count": rows.len(),
                "columns": ["x", "y", "z"],
                "rows": rows,
            });
        }
        if b.drawn {
            out["way"] = json!(way.drawn());
        }
        if !b.angles.is_empty() {
            let at = proof::at(e, &b.angles)
                .map_err(|p| with_problems(422, p.code, p.to_string(), &[*p]))?;
            let [mut xy, mut z] = [0.0_f64; 2];
            for off in at.iter().map(|a| a.0.off()) {
                (xy, z) = (xy.max(off[0].hypot(off[1])), z.max(off[2].abs()));
            }
            out["asked"] = json!({ "count": at.len(), "farthestXyMm": xy, "farthestZMm": z });
            if b.tell {
                out["atAngles"] = at.into_iter().map(|a| a.1).collect();
            }
        }
        Ok(Reply::json(200, &out))
    }
}
