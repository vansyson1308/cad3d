//! From numbers to solids, all by the kernel: each part about its own origin, feature by feature.
//! A solid drawn or turned from a sketch is held to the volume its figures give in closed form; a
//! finished part is proved one sound solid. What the kernel refuses is told by the feature it
//! belongs to, and nothing stands in its place.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Instant;

use lightdock::build::{Failure, VOLUME_TOLERANCE, proved};
use serde::Serialize;
use serde_json::json;
use springrep::{
    Error,
    ctx::{self, Ctx},
    math::Transform,
    topo::Brep,
};

use crate::expr::said;
use crate::problem::Problem;
use crate::resolve::{Part, Step};

/// The work was stopped from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canceled;

/// How far a feature got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Built,
    Failed,
    /// It is made of one that failed, or stands after it.
    NotBuilt,
    /// The body does not need it.
    Unused,
}

/// What became of a feature.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureReport {
    pub id: String,
    pub status: Status,
    /// How many solids it is: more than one for a pattern.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bodies: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_mm3: Option<f64>,
}

/// One part under way or done.
#[derive(Clone, Debug)]
pub struct Built {
    pub body: Option<Arc<Brep>>,
    /// The features in the order they were made, then those not needed.
    pub features: Vec<FeatureReport>,
    pub problems: Vec<Problem>,
    /// The solids of every feature on the way, but for the one that is the body.
    pub made: BTreeMap<String, Vec<Body>>,
    pub milliseconds: u64,
}

/// `b` moved by `t`.
pub fn moved(b: &Brep, t: &Transform) -> Brep {
    let mut b = b.clone();
    b.transform(t);
    b
}

/// A solid of a feature, and the number of the copy it is where that is a pattern.
#[derive(Clone, Debug)]
pub struct Body {
    pub brep: Brep,
    pub number: Option<u32>,
}

enum Stop {
    Canceled,
    Problem(Box<Problem>),
}

/// What the kernel says, told as a problem of the feature at `path`.
fn refused(path: &str) -> impl Fn(Error) -> Stop + '_ {
    move |e| {
        let fix = match &e {
            Error::Canceled => return Stop::Canceled,
            Error::InvalidInput(_) => {
                "Kiểm kích thước và vị trí của feature này: chúng không tạo thành khối."
            }
            Error::Unsupported(_) => {
                "Kernel chưa dựng được hình này. Thử dựng cách khác, ví dụ tách thành nhiều feature đơn giản hơn."
            }
            _ => {
                "Thử tránh mặt trùng nhau hoặc chạm sượt giữa các khối, ví dụ cho dao cắt dài hơn chi tiết."
            }
        };
        Stop::Problem(Box::new(
            Problem::new(
                "feature_failed",
                path,
                format!("Kernel không dựng được feature này: {e}."),
                fix,
            )
            .with(json!({ "kernel": e.to_string() })),
        ))
    }
}

/// One solid of the volume its figures give, or a problem of the feature at `path`.
fn figured(ctx: &Ctx, b: Brep, due: f64, path: &str) -> Result<Body, Stop> {
    let is = ctx::measure::volume(ctx, &b).map_err(refused(path))?;
    let off = (is - due).abs();
    if off > VOLUME_TOLERANCE * due.abs().max(1.0) {
        let p = Problem::new(
            "feature_mismatch",
            path,
            format!(
                "Khối kernel dựng có thể tích {} mm³, tính từ kích thước là {} mm³.",
                said(is),
                said(due)
            ),
            "Đây là sai lệch của phép dựng, không phải của người dùng. Dừng ở đây và báo lại kèm mô hình.",
        );
        let told = json!({ "volumeMm3": is, "expectedMm3": due });
        return Err(Stop::Problem(Box::new(p.with(told))));
    }
    Ok(Body {
        brep: b,
        number: None,
    })
}

type Done = BTreeMap<String, Vec<Body>>;

/// Makes the feature `id` of what is `done`.
fn feature(
    ctx: &Ctx,
    id: &str,
    step: &Step,
    done: &Done,
    path: &str,
    cautions: &mut Vec<Problem>,
) -> Result<Vec<Body>, Stop> {
    let no = refused(path);
    let one = |b: Brep| {
        vec![Body {
            brep: b,
            number: None,
        }]
    };
    Ok(match step {
        Step::Extrude {
            profile,
            frame,
            length,
            volume,
        } => {
            let b = ctx::sweep::extrude(ctx, profile, frame, *length, id).map_err(no)?;
            vec![figured(ctx, b, *volume, path)?]
        }
        Step::Revolve {
            profile,
            frame,
            origin,
            direction,
            radians,
            volume,
        } => {
            let b = ctx::sweep::revolve(ctx, profile, frame, *origin, *direction, *radians, id);
            vec![figured(ctx, b.map_err(no)?, *volume, path)?]
        }
        Step::Pattern { of, copies } => copies
            .iter()
            .map(|c| Body {
                brep: moved(&done[of][0].brep, &c.to),
                number: Some(c.number),
            })
            .collect(),
        Step::Union(of) => {
            let all: Vec<&Brep> = of
                .iter()
                .flat_map(|id| &done[id])
                .map(|b| &b.brep)
                .collect();
            one(ctx::boolean::union_all(ctx, &all).map_err(no)?)
        }
        Step::Cut { from, tools } => {
            let target = &done[from][0].brep;
            let mut all = Vec::new();
            for (k, tool) in tools.iter().enumerate() {
                let mut missed = Vec::new();
                let bodies = &done[tool];
                for b in bodies {
                    match ctx::boolean::intersection(ctx, target, &b.brep) {
                        Ok(both) if both.solid_ids().next().is_none() => {
                            missed.push(b.number.unwrap_or(1));
                        }
                        Err(Error::Canceled) => return Err(Stop::Canceled),
                        // Whether it can be cut is for the cut to say.
                        _ => {}
                    }
                }
                if !missed.is_empty() {
                    let which = if bodies.len() == 1 {
                        format!("Dao cắt “{tool}” không chạm vào “{from}”")
                    } else {
                        let list: Vec<String> = missed.iter().map(u32::to_string).collect();
                        format!(
                            "Bản số {} của “{tool}” không chạm vào “{from}”",
                            list.join(", ")
                        )
                    };
                    let p = Problem::new(
                        "tool_misses",
                        format!("{path}.tools.{k}"),
                        format!("{which} nên không cắt gì."),
                        "Kiểm vị trí và chiều dài dao cắt.",
                    );
                    let told = json!({ "tool": tool, "copies": missed });
                    cautions.push(p.with(told).caution());
                }
                all.extend(bodies.iter().map(|b| &b.brep));
            }
            one(ctx::boolean::difference_all(ctx, target, &all).map_err(no)?)
        }
    })
}

/// Makes the part `id`.
pub fn part(ctx: &Ctx, id: &str, p: &Part) -> Result<Built, Canceled> {
    let began = Instant::now();
    let mut out = Built {
        body: None,
        features: Vec::new(),
        problems: Vec::new(),
        made: BTreeMap::new(),
        milliseconds: 0,
    };
    let mut done = Done::new();
    let mut failed = false;
    for f in &p.order {
        let mut report = FeatureReport {
            id: f.clone(),
            status: Status::NotBuilt,
            bodies: None,
            volume_mm3: None,
        };
        if !failed {
            let path = format!("parts.{id}.features.{f}");
            let mut cautions = Vec::new();
            let work = || -> Result<(Vec<Body>, f64), Stop> {
                let made = feature(ctx, f, &p.steps[f], &done, &path, &mut cautions)?;
                let mut volume = 0.0;
                for b in &made {
                    volume += ctx::measure::volume(ctx, &b.brep).map_err(refused(&path))?;
                }
                Ok((made, volume))
            };
            let made = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
                let m = "Kernel dừng đột ngột khi dựng feature này.";
                let p = Problem::new(
                    "feature_failed",
                    &path,
                    m,
                    "Thử đổi kích thước hoặc cách dựng, và báo lại kèm mô hình.",
                );
                Err(Stop::Problem(Box::new(p)))
            });
            match made {
                Ok((made, volume)) => {
                    report.status = Status::Built;
                    report.bodies = Some(made.len());
                    report.volume_mm3 = Some(volume);
                    out.problems.append(&mut cautions);
                    done.insert(f.clone(), made);
                }
                Err(Stop::Canceled) => return Err(Canceled),
                Err(Stop::Problem(p)) => {
                    failed = true;
                    report.status = Status::Failed;
                    out.problems.push(*p);
                }
            }
        }
        out.features.push(report);
    }
    let unused = p.steps.keys().filter(|f| !p.order.contains(f));
    out.features.extend(unused.map(|f| FeatureReport {
        id: f.clone(),
        status: Status::Unused,
        bodies: None,
        volume_mm3: None,
    }));
    if !failed {
        let body = done
            .remove(&p.body)
            .expect("the body was made")
            .remove(0)
            .brep;
        match sound(ctx, id, &p.body, &body)? {
            Some(p) => out.problems.push(p),
            None => out.body = Some(Arc::new(body)),
        }
    }
    out.made = done;
    out.milliseconds = began.elapsed().as_millis() as u64;
    Ok(out)
}

/// What keeps `b` from being the part `id`: one sound solid.
fn sound(ctx: &Ctx, id: &str, body: &str, b: &Brep) -> Result<Option<Problem>, Canceled> {
    let path = format!("parts.{id}.features.{body}");
    let solids = b.solid_ids().count();
    if solids != 1 {
        let (m, fix) = if solids == 0 {
            (
                "Chi tiết không còn vật liệu nào.".to_string(),
                "Dao cắt lấy đi toàn bộ khối. Kiểm kích thước của chúng.",
            )
        } else {
            (
                format!("Chi tiết rời thành {solids} khối tách nhau."),
                "Mỗi chi tiết phải là một khối liền. Nối các khối bằng union chạm nhau, hoặc tách thành nhiều chi tiết.",
            )
        };
        let p = Problem::new("body_not_one_solid", path, m, fix);
        return Ok(Some(p.with(json!({ "solids": solids }))));
    }
    match proved(ctx, b, "Kiểm khối") {
        Ok(()) => Ok(None),
        Err(Failure::Canceled) => Err(Canceled),
        Err(e) => {
            let m = format!("Khối dựng ra không đạt phép kiểm của kernel: {e}.");
            let fix = "Tránh các mặt chỉ chạm nhau ở một điểm hoặc một đường.";
            Ok(Some(Problem::new("feature_failed", path, m, fix)))
        }
    }
}
