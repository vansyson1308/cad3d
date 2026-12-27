//! What a word on the way of a tool is a word on, and what it is not: `hsa.scope/v1`, see
//! `docs/scope.v1.schema.json`. One end of one shaft is held to a target. Whatever else moves is
//! drawn, joined and swept with the rest, and nobody has said where it is to go; and that a joint
//! says two parts move on each other in one way is no sign that a rail or a bearing holds them so.
//! It is worked out from the model each time, and nothing in it can be passed.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use springrep::ctx::{self, Ctx};
use springrep::distance::Selection;
use springrep::math::Transform;

use crate::build::Canceled;
use crate::expr::said;
use crate::model::Model;
use crate::motion::{Joint, JointOp, Motion};
use crate::record;
use crate::review::Examined;

pub const SCHEMA: &str = "hsa.scope/v1";
/// Nobody holds whether anything keeps the parts of a joint on their way.
pub const UNVERIFIED: &str = "UNVERIFIED";
/// All of it together is never judged.
pub const NOT_JUDGED: &str = "NOT_JUDGED";
/// Finding the home switch turns the shaft from where nobody knows it stands.
pub const HOMING: &str = "homing_not_looked_at";
/// So many joints are named in a sentence, and the rest counted: each is in `support` all the same.
const NAMED: usize = 40;

/// Which parts move, and which of them have a share in where the judged end goes.
pub(crate) struct Net<'a> {
    motion: &'a Motion,
    /// The parts that stand still: what is said to, and what is held to it.
    still: BTreeSet<&'a str>,
    /// What the driver turns.
    shaft: &'a str,
}

impl<'a> Net<'a> {
    pub(crate) fn of(motion: &'a Motion) -> Option<Net<'a>> {
        let JointOp::Revolute { base, moving } = &motion.joints.get(&motion.driver.joint)?.op
        else {
            return None;
        };
        let mut still: BTreeSet<&str> = motion.ground.iter().map(String::as_str).collect();
        let held = |j: &'a Joint| matches!(j.op, JointOp::Fixed { .. }).then(|| j.op.parts());
        let held: Vec<[&str; 2]> = motion.joints.values().filter_map(held).collect();
        loop {
            let before = still.len();
            for [a, b] in &held {
                if still.contains(a) || still.contains(b) {
                    still.extend([*a, *b]);
                }
            }
            if still.len() == before {
                break;
            }
        }
        let [base, moving] = [base.on.as_str(), moving.on.as_str()];
        let shaft = if still.contains(moving) { base } else { moving };
        Some(Net {
            motion,
            still,
            shaft,
        })
    }

    /// Whether the placed part `id` stands still.
    pub(crate) fn stands(&self, id: &str) -> bool {
        self.still.contains(id)
    }

    /// What stands still and the shaft are one: where the shaft stands is what is asked with.
    fn node(&self, part: &'a str) -> &'a str {
        if self.still.contains(part) {
            self.shaft
        } else {
            part
        }
    }

    /// Every part that moves.
    fn moving(&self) -> BTreeSet<&'a str> {
        let all = self.motion.joints.values().flat_map(|j| j.op.parts());
        all.filter(|p| !self.still.contains(p)).collect()
    }

    /// The moving parts that a way through the joints from the shaft to `end` can lead through, see
    /// [`between`]. No other can have a share in where `end` goes; one of these need not.
    fn on_the_way(&self, end: &'a str) -> BTreeSet<&'a str> {
        let joints = self.motion.joints.values();
        let lines: Vec<[&str; 2]> = joints.map(|j| j.op.parts().map(|p| self.node(p))).collect();
        let mut all = between(&lines, self.shaft, self.node(end));
        all.retain(|p| !self.stands(p));
        all
    }

    /// The moving parts that have a share in where the point `probe` goes: without the part, what is
    /// left of the joints no longer holds the point, in one pose or another of the turn. A slide that
    /// rides on another, and is pushed from the shaft too, lies on a way from the shaft to all that the
    /// other carries, and yet that goes where it goes without it. Where no pose is to be had, all that
    /// lies on the way is told.
    fn chain(&self, e: &Examined, probe: &str, end: &'a str) -> BTreeSet<&'a str> {
        let way = self.on_the_way(end);
        self.needed(e, probe, &way).unwrap_or(way)
    }

    fn needed(
        &self,
        e: &Examined,
        probe: &str,
        way: &BTreeSet<&'a str>,
    ) -> Option<BTreeSet<&'a str>> {
        let study = e.study.as_ref()?;
        let solver = study.solver.as_ref()?;
        let point = study.plan.watched.iter().find(|w| w.id == probe)?;
        let (from, to) = solver.reach().whole?;
        let poses = LOOKED_AT.map(|share| solver.pose(from + share * (to - from)).ok());
        let poses: Vec<&[Transform]> = poses
            .iter()
            .flatten()
            .map(|p| p.bodies.as_slice())
            .collect();
        let m = solver.mechanism();
        let body = |id: &&str| m.bodies.iter().position(|b| b.id == **id);
        let asked: BTreeSet<usize> = way.iter().map(body).collect::<Option<_>>()?;
        let still: BTreeSet<usize> = self.still.iter().filter_map(body).collect();
        let among = &asked | &still;
        let found = m.hangs_on(&poses, point.body, point.point, &among, &asked)?;
        Some(
            way.iter()
                .copied()
                .filter(|p| body(p).is_some_and(|k| found.contains(&k)))
                .collect(),
        )
    }
}

/// Where in the turn it is asked what the tool hangs on, as shares of what can be reached: away from
/// the ends and from each other, and at no angle that a drawing is likely to be made for.
const LOOKED_AT: [f64; 3] = [0.1337, 0.4142, 0.7713];

/// What a way along `lines` from `start` to `end`, which goes through nothing twice, can lead
/// through, both of them included; `end` alone where there is none. It is what no single other thing
/// cuts off from both ends: the block of the line that joins the two directly. J. Hopcroft and
/// R. Tarjan, "Algorithm 447: efficient algorithms for graph manipulation", *CACM* 16 (6), 1973, on
/// blocks; the nets here are small, so each thing is simply taken out in turn.
fn between<'a>(lines: &[[&'a str; 2]], start: &'a str, end: &'a str) -> BTreeSet<&'a str> {
    let mut beside: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for [a, b] in lines {
        beside.entry(a).or_default().insert(b);
        beside.entry(b).or_default().insert(a);
    }
    let reached = |from: &[&'a str], without: Option<&str>| {
        let mut seen: BTreeSet<&str> = from.iter().copied().collect();
        let mut next: Vec<&str> = from.to_vec();
        while let Some(p) = next.pop() {
            for q in beside.get(p).into_iter().flatten() {
                if Some(*q) != without && seen.insert(q) {
                    next.push(q);
                }
            }
        }
        seen
    };
    let mut all = reached(&[start], None);
    if !all.contains(end) {
        return BTreeSet::from([end]);
    }
    for out in beside.keys() {
        let ends: Vec<&str> = [start, end].into_iter().filter(|e| e != out).collect();
        let left = reached(&ends, Some(out));
        all.retain(|p| p == out || left.contains(p));
    }
    all
}

/// A figure to look at, to a millionth: what lies below that is the working of the program.
pub(crate) fn figure(v: f64) -> f64 {
    // Adding nothing makes -0 a plain 0.
    (v * 1e6).round() / 1e6 + 0.0
}

/// How far the solids of two placed parts are apart where they stand in the model, mm. None where
/// one of them could not be made, or the distance could not be told.
fn apart(ctx: &Ctx, e: &Examined, parts: [&str; 2]) -> Result<Option<f64>, Canceled> {
    let there = |id: &str| {
        let p = e.placed().iter().find(|p| p.id == id)?;
        e.there(p)
    };
    let (Some(a), Some(b)) = (there(parts[0]), there(parts[1])) else {
        return Ok(None);
    };
    if ctx.is_canceled() {
        return Err(Canceled);
    }
    match ctx::distance::closest(ctx, &a, &Selection::body(&a), &b, &Selection::body(&b)) {
        Ok(c) => Ok(Some(figure(c.distance))),
        Err(springrep::Error::Canceled) => Err(Canceled),
        Err(_) => Ok(None),
    }
}

/// The codes of what is taken for granted, each with the joints it is said of.
fn granted(m: &Model, motion: &Motion) -> Vec<Value> {
    let mut all: Vec<(String, BTreeSet<&str>)> = Vec::new();
    for a in record::assumptions(m) {
        let code = a["code"].as_str().unwrap_or_default().to_string();
        let of = a["on"].as_str().and_then(|on| on.rsplit_once("motion."));
        let joints: Vec<&str> = match of.and_then(|(_, on)| on.split_once('.')) {
            Some(("joints", id)) => motion.joints.get_key_value(id).into_iter().collect(),
            // The joints between the same two parts.
            Some(("contacts", id)) => {
                let between = motion.contacts.get(id).map(|c| c.between.each_ref());
                let same = |j: &Joint| {
                    between.is_some_and(|[a, b]| {
                        let [x, y] = j.op.parts();
                        (a == x && b == y) || (a == y && b == x)
                    })
                };
                motion.joints.iter().filter(|(_, j)| same(j)).collect()
            }
            _ => Vec::new(),
        }
        .into_iter()
        .map(|(id, _)| id.as_str())
        .collect();
        match all.iter_mut().find(|(c, _)| *c == code) {
            Some((_, of)) => of.extend(joints),
            None => all.push((code, joints.into_iter().collect())),
        }
    }
    let homing = BTreeSet::from([motion.driver.joint.as_str()]);
    all.push((HOMING.into(), homing));
    all.into_iter()
        .map(|(code, joints)| json!({ "code": code, "joints": joints }))
        .collect()
}

/// Nearer than this the two parts of a joint are not said to stand apart, mm.
const NEAR: f64 = 1.0;

fn listed(all: &[String]) -> String {
    let told = all[..all.len().min(NAMED)].join(", ");
    match all.len().saturating_sub(NAMED) {
        0 => told,
        more => format!("{told} và {more} khớp nữa"),
    }
}

/// Of what a word on the way of the tool of `e` is one. None where nothing in it moves.
pub fn scope(ctx: &Ctx, e: &Examined) -> Result<Option<Value>, Canceled> {
    let m = &e.model;
    let Some((motion, net)) = m
        .motion
        .as_ref()
        .and_then(|motion| Some((motion, Net::of(motion)?)))
    else {
        return Ok(None);
    };
    let judged = m.target.as_ref().and_then(|t| {
        let tool = motion.probes.get(&t.tool)?;
        Some((t.tool.as_str(), tool.on.as_str(), t.frame.as_str()))
    });
    let moving = net.moving();
    let chain: Vec<&str> = match judged {
        Some((tool, part, _)) => net.chain(e, tool, part).into_iter().collect(),
        None => Vec::new(),
    };
    let probes = |part: &str| -> Vec<&str> {
        let on = motion.probes.iter().filter(|(_, p)| p.on == part);
        on.map(|(id, _)| id.as_str()).collect()
    };
    let rest: Vec<(&str, Vec<&str>)> = moving
        .iter()
        .filter(|p| !chain.contains(p))
        .map(|p| (*p, probes(p)))
        .collect();
    // Points on what the tool goes by, or on the tool itself, that have no target of their own.
    let others: Vec<(&str, &str)> = (motion.probes.iter())
        .map(|(id, p)| (id.as_str(), p.on.as_str()))
        .filter(|(id, on)| chain.contains(on) && judged.is_some_and(|(tool, _, _)| tool != *id))
        .collect();

    let mut support = Vec::new();
    let mut named = Vec::new();
    for (id, j) in &motion.joints {
        if matches!(j.op, JointOp::Fixed { .. }) {
            continue;
        }
        let parts @ [base, moving] = j.op.parts();
        let mm = apart(ctx, e, parts)?;
        named.push(match mm {
            // Of parts that touch or all but touch there is nothing to say.
            Some(mm) if mm > NEAR => format!("{id} (hai bên cách nhau {} mm)", said(mm)),
            _ => id.clone(),
        });
        support.push(json!({
            "joint": id, "type": j.op.name(), "base": base, "moving": moving,
            "status": UNVERIFIED, "apartMm": mm,
        }));
    }

    let mut says = Vec::new();
    says.push(match judged {
        Some((tool, part, frame)) => format!(
            "Chỉ một đầu được chấm theo đường mục tiêu: điểm “{tool}” trên “{part}”, trong hệ trục của “{frame}”."
        ),
        None => "Mô hình không có đường mục tiêu, nên không đầu nào được chấm.".into(),
    });
    if !rest.is_empty() {
        let one = |(part, probes): &(&str, Vec<&str>)| match probes.as_slice() {
            [] => (*part).to_string(),
            some => format!("{part} (điểm theo dõi {})", some.join(", ")),
        };
        let all: Vec<String> = rest.iter().map(one).collect();
        says.push(format!(
            "Chưa chấm: {}. Các chi tiết này có chuyển động nhưng không có đường mục tiêu nào. Phép quét chỉ soát khối của chúng có chồng nhau hay không.",
            all.join(", ")
        ));
    }
    if !others.is_empty() {
        let all = others.iter().map(|(id, on)| format!("{id} (trên {on})"));
        says.push(format!(
            "Cũng chưa chấm các điểm theo dõi: {}. Chúng nằm trên chi tiết có phần trong đường được chấm, nhưng riêng chúng không có đường mục tiêu nào.",
            all.collect::<Vec<_>>().join(", ")
        ));
    }
    if !named.is_empty() {
        says.push(format!(
            "Chưa kiểm chứng có ray, ổ trục hay rãnh nào giữ các khớp sau: {}. Hai bên khớp nằm sát nhau cũng không có nghĩa là đã được đỡ.",
            listed(&named)
        ));
    }
    says.push("Lúc dò cữ, trục quay từ chỗ chưa biết, nên các chi tiết có thể đi qua mọi điểm của vòng. Chưa kiểm khoảng cách tới vật được làm hay mặt bàn ở đoạn này.".into());
    says.push(
        "Chưa kết luận gì về cả máy: không nói nó lắp được, chạy được hay chịu được lực.".into(),
    );

    Ok(Some(json!({
        "schema": SCHEMA,
        "contentHash": e.content_hash,
        "judged": judged.map(|(tool, part, frame)| json!({ "tool": tool, "part": part, "frame": frame })),
        "chain": chain,
        "notJudged": rest.iter().map(|(part, probes)| json!({ "part": part, "probes": probes })).collect::<Vec<_>>(),
        "otherProbes": others.iter().map(|(id, on)| json!({ "probe": id, "part": on })).collect::<Vec<_>>(),
        "support": support,
        "assumptions": granted(m, motion),
        "machine": NOT_JUDGED,
        "says": says,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All ways from `at` to `end` that go through nothing twice, each gone in turn.
    fn gone<'a>(
        lines: &[[&'a str; 2]],
        end: &str,
        way: &mut Vec<&'a str>,
        out: &mut BTreeSet<&'a str>,
    ) {
        let at = way[way.len() - 1];
        if at == end {
            out.extend(way.iter());
            return;
        }
        for [a, b] in lines {
            for (from, to) in [(a, b), (b, a)] {
                if *from == at && !way.contains(to) {
                    way.push(to);
                    gone(lines, end, way, out);
                    way.pop();
                }
            }
        }
    }

    #[test]
    fn the_chain_is_what_every_way_through_the_joints_leads_through() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 33) as usize % n
        };
        let (mut cut, mut whole, mut none) = (0, 0, 0);
        for _ in 0..3000 {
            let n = 2 + next(names.len() - 1);
            let lines: Vec<[&str; 2]> = (0..1 + next(11))
                .map(|_| [names[next(n)], names[next(n)]])
                .collect();
            let (start, end) = (names[next(n)], names[next(n)]);
            let mut by_hand = BTreeSet::new();
            gone(&lines, end, &mut vec![start], &mut by_hand);
            if by_hand.is_empty() {
                by_hand.insert(end);
                none += 1;
            } else if by_hand.len() == n {
                whole += 1;
            } else {
                cut += 1;
            }
            assert_eq!(
                between(&lines, start, end),
                by_hand,
                "{lines:?} {start} {end}"
            );
        }
        // The three kinds were all there to be told apart.
        assert!(
            cut > 300 && whole > 100 && none > 300,
            "{cut} {whole} {none}"
        );
    }
}
