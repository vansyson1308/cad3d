//! What comes of a model's joints: the mechanism in numbers, where every part stands for any angle
//! of its driver, and what does not go. The solving is done in the crate `kinematics`, which knows
//! nothing of models; this names what it is asked and what it answers.
//!
//! It is geometry and nothing else. Joints are ideal: no play, no friction, no weight, no force.
//! That a pose is solved does not say that the material has room to get there: that is what
//! [`crate::sweep`] looks at.

use std::time::Instant;

use kinematics::mechanism::{Body, Fault, Joint, Kind as Joins, Mechanism, Residual};
use kinematics::solve::{MAX_RANGE, NoPose, Pose, Solver, VERSION};
use lightdock::spec::sha256_hex;
use serde_json::{Value, json};
use springrep::math::{Frame, Transform, Vec3};

use crate::expr::{Kind, said};
use crate::model::join;
use crate::motion::{Contact, JointOp, Motion, Side};
use crate::problem::Problem;
use crate::resolve::{Placed, Reader, missing};
use crate::review::{plain, rows};

/// Two directions of a joint are square to each other within this.
const SQUARE: f64 = 1e-9;
/// How far past its bounds a joint may go for it to be rounding: mm, and degrees.
pub const PAST_MM: f64 = 1e-6;
pub const PAST_DEG: f64 = 1e-6;

/// Said beside every result: what a solved pose does not tell.
pub const NOT_CHECKED: [&str; 5] = [
    "Lực, mô-men, ma sát, khối lượng, quán tính và tốc độ thật",
    "Độ rơ, dung sai chế tạo và biến dạng của các khớp",
    "Độ bền, độ mòn, bôi trơn và nhiệt",
    "Động cơ, bộ điều khiển và nguồn: góc trục là số cho trước",
    "Đo trên vật thật: chưa có phép đo nào",
];

/// A point to be told of at each pose.
#[derive(Clone, Debug)]
pub struct Watched {
    pub id: String,
    pub title: Option<String>,
    pub body: usize,
    pub point: Vec3,
    /// The part whose axes it is told in besides.
    pub within: Option<usize>,
}

/// Where two parts are meant to touch, in numbers.
#[derive(Clone, Debug)]
pub struct Meant {
    pub id: String,
    pub title: Option<String>,
    pub between: [usize; 2],
    pub on: usize,
    pub origin: Vec3,
    /// A unit vector.
    pub axis: Vec3,
    pub radius: f64,
    pub from: f64,
    pub to: f64,
    pub depth: f64,
}

/// The declared motion in numbers. Bodies are the placed parts, in their order.
#[derive(Clone, Debug)]
pub struct Plan {
    pub mechanism: Mechanism,
    pub from: f64,
    pub to: f64,
    /// Degrees in a second.
    pub speed: Option<f64>,
    pub watched: Vec<Watched>,
    pub meant: Vec<Meant>,
}

impl Reader<'_> {
    /// The placed part `id`.
    fn placed(&mut self, placed: &[Placed], id: &str, path: &str) -> Option<usize> {
        let found = placed.iter().position(|p| p.id == id);
        if found.is_none() {
            let copies: Vec<&String> = placed
                .iter()
                .filter(|p| p.occurrence == id)
                .map(|p| &p.id)
                .collect();
            self.problems.push(if copies.is_empty() {
                missing(path, "chi tiết được đặt", id, placed.iter().map(|p| &p.id))
            } else {
                let m = format!(
                    "“{id}” là một nhóm {} bản, cần nêu đúng một bản.",
                    copies.len()
                );
                let fix = format!("Dùng ID của một bản, ví dụ {}.", copies[0]);
                Problem::new("reference_is_group", path, m, fix)
            });
        }
        found
    }

    fn side(&mut self, placed: &[Placed], s: &Side, path: &str) -> Option<(usize, Frame)> {
        let on = self.placed(placed, &s.on, &join(path, "on"));
        let origin = self.place(&s.origin, &join(path, "origin"));
        let axis = self.way(&s.axis, "axis_invalid", &join(path, "axis"));
        let x = self.way(&s.x, "axis_invalid", &join(path, "x"));
        let (on, origin, axis, x) = (on?, origin?, axis?, x?);
        if axis.dot(x).abs() > SQUARE {
            let m = "x không vuông góc với axis của khớp.";
            let fix = "Hướng x là mốc tính góc hoặc hành trình: chọn hướng vuông góc với axis.";
            self.no("plane_invalid", &join(path, "x"), m, fix);
            return None;
        }
        let frame = Frame::new(origin, axis, x).ok()?;
        Some((on, frame))
    }

    fn meant(&mut self, placed: &[Placed], id: &str, c: &Contact, path: &str) -> Option<Meant> {
        let at = join(path, "between");
        let a = self.placed(placed, &c.between[0], &join(&at, "0"));
        let b = self.placed(placed, &c.between[1], &join(&at, "1"));
        let region = join(path, "region");
        let on = self.placed(placed, &c.on, &join(&region, "on"));
        let origin = self.place(&c.origin, &join(&region, "origin"));
        let axis = self.way(&c.axis, "axis_invalid", &join(&region, "axis"));
        let radius = self.length(&c.radius, &join(&region, "radius"));
        let from = self.length(&c.from, &join(&region, "from"));
        let to = self.length(&c.to, &join(&region, "to"));
        let depth = self.length(&c.depth, &join(path, "depth"));
        let (a, b, on) = (a?, b?, on?);
        let (radius, from, to, depth) = (radius?, from?, to?, depth?);
        if on != a && on != b {
            let m = "Vùng tiếp xúc phải nằm trên một trong hai chi tiết của “between”.";
            self.no(
                "reference_missing",
                &join(&region, "on"),
                m,
                "Sửa region.on.",
            );
            return None;
        }
        if radius <= 0.0 || to <= from {
            let m = "Vùng tiếp xúc không có thể tích.";
            self.no(
                "extent_invalid",
                &region,
                m,
                "radius trên 0, to lớn hơn from.",
            );
            return None;
        }
        // Deeper than this it is no longer a matter of touching.
        if !(1e-6..=0.5).contains(&depth) {
            let m = format!("depth = {} mm ngoài khoảng 0,000001 đến 0,5.", said(depth));
            let fix = "Đây là độ chính xác khi soát tiếp xúc, không phải độ dôi lắp ghép.";
            self.no("out_of_range", &join(path, "depth"), m, fix);
            return None;
        }
        Some(Meant {
            id: id.into(),
            title: c.title.clone(),
            between: [a, b],
            on,
            origin: origin?,
            axis: axis?,
            radius,
            from,
            to,
            depth,
        })
    }

    /// The declared motion in numbers, every part and joint it names found.
    pub(crate) fn plan(&mut self, m: &Motion, placed: &[Placed]) -> Option<Plan> {
        let mut bodies: Vec<Body> = placed
            .iter()
            .map(|p| Body {
                id: p.id.clone(),
                placed: p.to,
                ground: false,
            })
            .collect();
        for (k, id) in m.ground.iter().enumerate() {
            if let Some(b) = self.placed(placed, id, &format!("motion.ground.{k}")) {
                bodies[b].ground = true;
            }
        }
        let mut joints = Vec::new();
        for (id, j) in &m.joints {
            let path = format!("motion.joints.{id}");
            joints.extend(self.joint(placed, id, j, &path));
        }
        let path = "motion.driver";
        let driver = m.joints.keys().position(|id| *id == m.driver.joint);
        if driver.is_none() {
            let at = join(path, "joint");
            self.problems
                .push(missing(&at, "khớp", &m.driver.joint, m.joints.keys()));
        }
        let from = self.figure(&m.driver.from, Kind::Angle, &join(path, "from"));
        let to = self.figure(&m.driver.to, Kind::Angle, &join(path, "to"));
        let at = join(path, "speed");
        let speed = match &m.driver.speed {
            None => Some(None),
            Some(e) => self.figure(e, Kind::Number, &at).map(Some),
        };
        if let Some(Some(s)) = speed
            && !(s > 0.0 && s <= 36_000.0)
        {
            let m = format!("Tốc độ {} độ/giây phải trên 0 và không quá 36000.", said(s));
            let fix = "Tốc độ chỉ gắn thời gian cho từng góc. Chiều quay do from và to quyết định.";
            self.no("out_of_range", &at, m, fix);
        }
        if let (Some(from), Some(to)) = (from, to)
            && !(to > from && to - from <= MAX_RANGE && from.abs() <= MAX_RANGE)
        {
            let m = format!("Góc từ {}° đến {}° không dùng được.", said(from), said(to));
            let fix = format!("to phải lớn hơn from, cả đoạn không quá {MAX_RANGE}°.");
            self.no("extent_invalid", &join(path, "to"), m, &fix);
        }
        let watched: Vec<Option<Watched>> = m
            .probes
            .iter()
            .map(|(id, p)| {
                let path = format!("motion.probes.{id}");
                let body = self.placed(placed, &p.on, &join(&path, "on"));
                let point = self.place(&p.point, &join(&path, "point"));
                let within = match &p.within {
                    None => Some(None),
                    Some(w) => self.placed(placed, w, &join(&path, "in")).map(Some),
                };
                Some(Watched {
                    id: id.clone(),
                    title: p.title.clone(),
                    body: body?,
                    point: point?,
                    within: within?,
                })
            })
            .collect();
        let meant: Vec<Option<Meant>> = m
            .contacts
            .iter()
            .map(|(id, c)| self.meant(placed, id, c, &format!("motion.contacts.{id}")))
            .collect();
        if !self.problems.is_empty() {
            return None;
        }
        Some(Plan {
            mechanism: Mechanism {
                bodies,
                joints,
                driver: driver?,
            },
            from: from?,
            to: to?,
            speed: speed?,
            watched: watched.into_iter().collect::<Option<_>>()?,
            meant: meant.into_iter().collect::<Option<_>>()?,
        })
    }

    fn joint(
        &mut self,
        placed: &[Placed],
        id: &str,
        j: &crate::motion::Joint,
        path: &str,
    ) -> Option<Joint> {
        let kind = match j.op {
            JointOp::Fixed { .. } => Joins::Fixed,
            JointOp::Revolute { .. } => Joins::Revolute,
            JointOp::Prismatic { .. } => Joins::Prismatic,
            JointOp::PinInSlot { .. } => Joins::PinInSlot,
        };
        let sides = match &j.op {
            JointOp::Fixed { base, moving } => {
                [("base", base), ("moving", moving)].map(|(name, on)| {
                    let at = join(&join(path, name), "on");
                    self.placed(placed, on, &at).map(|b| (b, Frame::WORLD))
                })
            }
            JointOp::Revolute { base, moving } | JointOp::Prismatic { base, moving } => {
                [("base", base), ("moving", moving)]
                    .map(|(name, s)| self.side(placed, s, &join(path, name)))
            }
            JointOp::PinInSlot { pin, slot } => [("slot", slot), ("pin", pin)]
                .map(|(name, s)| self.side(placed, s, &join(path, name))),
        };
        let mut bound = |e: &Option<crate::expr::Expr>, name: &str| {
            let at = join(path, name);
            match e {
                None => Some(None),
                Some(e) if kind == Joins::Revolute => self.figure(e, Kind::Angle, &at).map(Some),
                Some(e) => self.length(e, &at).map(Some),
            }
        };
        let (min, max) = (bound(&j.min, "min"), bound(&j.max, "max"));
        let [a, b] = sides;
        let ((a, on_a), (b, on_b), min, max) = (a?, b?, min?, max?);
        if a == b {
            let m = "Khớp nối một chi tiết với chính nó.";
            self.no("reference_repeated", path, m, "Nêu hai chi tiết khác nhau.");
            return None;
        }
        if min.zip(max).is_some_and(|(min, max)| max < min) {
            let m = "max nhỏ hơn min.";
            self.no(
                "extent_invalid",
                &join(path, "max"),
                m,
                "Đổi hai giới hạn cho đúng thứ tự.",
            );
            return None;
        }
        let own = |v: f64| {
            if kind == Joins::Revolute {
                v.to_radians()
            } else {
                v
            }
        };
        Some(Joint {
            id: id.into(),
            kind,
            a,
            b,
            on_a,
            on_b,
            min: min.map(own),
            max: max.map(own),
        })
    }
}

/// The least and the most of a joint's angle or travel, each with the driver's angle it is at.
#[derive(Clone, Copy, Debug)]
pub struct Travel {
    pub least: (f64, f64),
    pub most: (f64, f64),
}

/// The motion of a model, ready to be asked.
#[derive(Clone, Debug)]
pub struct Study {
    /// The code of the model whose motion it is.
    pub content_hash: String,
    pub plan: Plan,
    /// None where the joints cannot be put into equations.
    pub solver: Option<Solver>,
    pub problems: Vec<Problem>,
    /// Per joint, over what can be reached. None for a fixed one, or where nothing can be solved.
    pub travels: Vec<Option<Travel>>,
    pub milliseconds: u64,
}

/// The code of the pose that the model of `content_hash` has at `angle` degrees of its driver. It is
/// the same wherever that pose is told or written down, so that a picture, an answer and a file can
/// be held to each other. Angles that agree to nine decimals are one pose.
pub fn pose_hash(content_hash: &str, angle: f64) -> String {
    let angle = (angle * 1e9).round() / 1e9 + 0.0;
    sha256_hex(format!("hsa.pose/v1\n{content_hash}\n{angle:.9}").as_bytes())
}

/// An angle or travel of the joint `j` in the unit it is told in.
pub fn told(j: &Joint, v: f64) -> f64 {
    if j.kind == Joins::Revolute {
        v.to_degrees()
    } else {
        v
    }
}

pub fn unit(j: &Joint) -> Option<&'static str> {
    match j.kind {
        Joins::Fixed => None,
        Joins::Revolute => Some("deg"),
        Joins::Prismatic | Joins::PinInSlot => Some("mm"),
    }
}

pub fn type_name(k: Joins) -> &'static str {
    match k {
        Joins::Fixed => "fixed",
        Joins::Revolute => "revolute",
        Joins::Prismatic => "prismatic",
        Joins::PinInSlot => "pin_in_slot",
    }
}

fn off_value(off: Residual) -> Value {
    json!({ "mm": off.mm, "deg": off.rad.to_degrees() })
}

impl Study {
    pub fn new(plan: Plan, content_hash: &str) -> Study {
        let began = Instant::now();
        let mut out = Study {
            content_hash: content_hash.into(),
            travels: vec![None; plan.mechanism.joints.len()],
            plan,
            solver: None,
            problems: Vec::new(),
            milliseconds: 0,
        };
        match Solver::new(out.plan.mechanism.clone(), out.plan.from, out.plan.to) {
            Ok(s) => {
                out.look(&s);
                out.solver = Some(s);
            }
            Err(faults) => {
                let all: Vec<Problem> = faults.iter().map(|f| out.fault(f, None)).collect();
                out.problems.extend(all);
            }
        }
        out.milliseconds = began.elapsed().as_millis() as u64;
        out
    }

    fn joint(&self, k: usize) -> &Joint {
        &self.plan.mechanism.joints[k]
    }

    fn body(&self, k: usize) -> &str {
        &self.plan.mechanism.bodies[k].id
    }

    fn path(&self, k: usize) -> String {
        format!("motion.joints.{}", self.joint(k).id)
    }

    fn names(&self, joints: &[usize]) -> Vec<&str> {
        joints.iter().map(|&k| self.joint(k).id.as_str()).collect()
    }

    /// What is wrong with it, and how far each joint goes.
    fn look(&mut self, s: &Solver) {
        let mut found: Vec<Problem> = s.faults().iter().map(|f| self.fault(f, Some(s))).collect();
        let f = s.freedom();
        if f.with_driver > 0 {
            found.push(self.no_pose(
                &NoPose::Undetermined {
                    free: f.free.clone(),
                },
                None,
            ));
            self.problems = found;
            return;
        }
        let reach = s.reach();
        let ends = [&reach.below, &reach.above];
        for (at, why) in ends.into_iter().flatten() {
            found.push(self.no_pose(why, Some(*at)));
            // From the placed pose there is no way on either side: one reason for both.
            if reach.whole.is_none() {
                break;
            }
        }
        if f.redundant > 0 && ends.iter().all(|e| e.is_none()) {
            let names = self.names(&f.redundant_in);
            let m = format!(
                "Có {} phương trình khớp nói lại điều các khớp khác đã nói ({}).",
                f.redundant,
                names.join(", ")
            );
            let fix = "Cơ cấu vẫn giải được vì chúng không mâu thuẫn. Bỏ khớp thừa nếu không cố ý: chi tiết thật khó khớp hoàn hảo như vậy.";
            let p = Problem::new("joint_redundant", "motion.joints", m, fix)
                .with(json!({ "equations": f.redundant, "among": names }));
            found.push(p.caution());
        }
        if let Some((from, to)) = reach.whole {
            for k in 0..self.travels.len() {
                if unit(self.joint(k)).is_none() {
                    continue;
                }
                let Ok([least, most]) = s.extremes_in(from, to, |p| p.joints[k].value) else {
                    continue;
                };
                self.travels[k] = Some(Travel { least, most });
                found.extend(self.past(k, least, most));
            }
        }
        self.problems = found;
    }

    /// Whether joint `k` goes past its bounds.
    fn past(&self, k: usize, least: (f64, f64), most: (f64, f64)) -> Vec<Problem> {
        let j = self.joint(k);
        let may = if j.kind == Joins::Revolute {
            PAST_DEG.to_radians()
        } else {
            PAST_MM
        };
        let mut out = Vec::new();
        let u = unit(j).unwrap_or_default();
        for (name, bound, (at, v), over) in
            [("min", j.min, least, false), ("max", j.max, most, true)]
        {
            let Some(b) = bound else { continue };
            if (if over { v - b } else { b - v }) <= may {
                continue;
            }
            let (v, b) = (told(j, v), told(j, b));
            let m = format!(
                "Khớp “{}” tới {} {u} khi trục ở {}°, vượt {name} = {} {u}.",
                j.id,
                said(v),
                said(at),
                said(b)
            );
            let fix = "Đổi kích thước hoặc khoảng góc của driver, hoặc sửa giới hạn nếu chi tiết thật cho phép đi xa hơn.";
            out.push(
                Problem::new("travel_exceeded", join(&self.path(k), name), m, fix).with(json!({
                    "joint": j.id,
                    "value": v,
                    "bound": b,
                    "unit": u,
                    "angle": at,
                })),
            );
        }
        out
    }

    fn fault(&self, f: &Fault, solver: Option<&Solver>) -> Problem {
        match f {
            Fault::NoGround => Problem::new(
                "ground_missing",
                "motion.ground",
                "Không chi tiết nào đứng yên.",
                "Nêu ID chi tiết đứng yên trong ground, ví dụ khung máy.",
            ),
            Fault::Driver { .. } => {
                let j = self.joint(self.plan.mechanism.driver);
                let m = if j.kind == Joins::Revolute {
                    format!("Khớp dẫn “{}” nối hai chi tiết đều đứng yên.", j.id)
                } else {
                    format!("Khớp dẫn “{}” không phải khớp quay.", j.id)
                };
                let fix = "driver.joint phải là một khớp revolute có ít nhất một chi tiết không thuộc ground.";
                Problem::new("driver_invalid", "motion.driver.joint", m, fix)
            }
            Fault::Loose { bodies } => {
                let ids: Vec<&str> = bodies.iter().map(|&b| self.body(b)).collect();
                let m = format!(
                    "Chưa biết các chi tiết này chuyển động thế nào: {}.",
                    ids.join(", ")
                );
                let fix = "Thêm khớp nối chúng về phần đứng yên, hoặc thêm vào ground nếu chúng đứng yên. Chương trình không tự khóa chi tiết nào.";
                Problem::new("part_loose", "motion.joints", m, fix).with(json!({ "parts": ids }))
            }
            Fault::NotFlat { joint, around } => {
                let ids = self.names(around);
                let m = format!(
                    "Khớp “{}” khép một vòng không phẳng qua {}.",
                    self.joint(*joint).id,
                    ids.join(", ")
                );
                let fix = "Vòng kín chỉ được hỗ trợ khi mọi trục quay song song nhau và mọi hướng trượt vuông góc với chúng. Kiểm tra axis của các khớp này, sai số hướng cho phép là 1e-9.";
                Problem::new("loop_unsupported", self.path(*joint), m, fix)
                    .with(json!({ "joint": self.joint(*joint).id, "around": ids }))
            }
            Fault::Placed { joint, off } => self.misplaced(*joint, *off, solver),
        }
    }

    /// Joint `k` does not hold where the parts are placed.
    fn misplaced(&self, k: usize, off: Residual, solver: Option<&Solver>) -> Problem {
        let j = self.joint(k);
        let (a, b) = (self.body(j.a), self.body(j.b));
        let m = format!(
            "Ở vị trí đặt, khớp “{}” giữa “{a}” và “{b}” lệch {} mm và {}°.",
            j.id,
            said(off.mm),
            said(off.rad.to_degrees())
        );
        let fix = "Đặt các chi tiết đúng một tư thế của cơ cấu, hoặc sửa điểm neo và trục của khớp. Tư thế giải được ở cùng góc trục nằm trong details.solved.";
        let solved = solver.and_then(|s| {
            let p = s.pose(s.placed_angle()).ok()?;
            let of = |b: usize| {
                json!({
                    "id": self.body(b),
                    "origin": plain(p.bodies[b].t),
                    "rotation": rows(&p.bodies[b]),
                })
            };
            Some(json!([of(j.a), of(j.b)]))
        });
        Problem::new("placement_off", self.path(k), m, fix).with(json!({
            "joint": j.id,
            "between": [a, b],
            "off": off_value(off),
            "solved": solved,
        }))
    }

    /// Why there is no pose at `angle`, or from it on.
    pub fn no_pose(&self, why: &NoPose, angle: Option<f64>) -> Problem {
        let at = angle.map_or(String::new(), |a| format!(" ở {}°", said(a)));
        match why {
            NoPose::OutOfRange => {
                let (from, to) = (self.plan.from, self.plan.to);
                let m = format!(
                    "Góc{at} ngoài khoảng của driver, {}° đến {}°.",
                    said(from),
                    said(to)
                );
                let fix = "Hỏi một góc trong khoảng, hoặc đổi driver.from, driver.to.";
                Problem::new("angle_out_of_range", "motion.driver", m, fix)
                    .with(json!({ "angle": angle, "from": from, "to": to }))
            }
            NoPose::Undetermined { free } => {
                let ids = self.names(free);
                let m = format!(
                    "Cho góc trục rồi cơ cấu vẫn còn tự do ở: {}.",
                    ids.join(", ")
                );
                let fix = "Thêm khớp còn thiếu, ví dụ chốt trong rãnh nối chi tiết đó với phần đã được dẫn. Chương trình không tự chọn vị trí cho bậc tự do còn lại.";
                Problem::new("underconstrained", "motion.joints", m, fix)
                    .with(json!({ "free": ids }))
            }
            NoPose::NoSolution {
                reached,
                off,
                contradictory,
            } => {
                let worst: Vec<Value> = off
                    .iter()
                    .map(|(k, r)| json!({ "joint": self.joint(*k).id, "off": off_value(*r) }))
                    .collect();
                let names = self.names(&off.iter().map(|o| o.0).collect::<Vec<_>>());
                let far = match reached {
                    Some(r) => format!(" Góc cuối còn tư thế: {}°.", said(*r)),
                    None => String::new(),
                };
                let details = json!({ "angle": angle, "lastAngle": reached, "joints": worst });
                if *contradictory {
                    let m = format!(
                        "Các khớp mâu thuẫn nhau{at}, không tư thế nào thỏa tất cả: {}.{far}",
                        names.join(", ")
                    );
                    let fix = "Bỏ hoặc sửa một trong các khớp thừa: chúng đòi hai điều khác nhau của cùng một chi tiết.";
                    Problem::new("joints_contradict", "motion.joints", m, fix).with(details)
                } else {
                    let m = format!(
                        "Cơ cấu không với tới được{at}: {} không khép lại.{far}",
                        names.join(", ")
                    );
                    let fix = "Thu hẹp khoảng góc của driver hoặc đổi chiều dài các khâu.";
                    Problem::new("no_solution", "motion.driver", m, fix).with(details)
                }
            }
            NoPose::Singular { near } => {
                let m = format!(
                    "Gần {}° cơ cấu ở vị trí kỳ dị: từ đó nó có thể đi tiếp theo hơn một cách.",
                    said(*near)
                );
                let fix = "Thu hẹp khoảng góc của driver để không đi qua đó, hoặc đổi chiều dài các khâu.";
                Problem::new("singular", "motion.driver", m, fix)
                    .with(json!({ "angle": angle, "near": near }))
            }
        }
    }

    /// Whether every angle of the driver has its one pose, as far as the solver went.
    pub fn is_solved(&self) -> bool {
        let whole = |s: &Solver| {
            let r = s.reach();
            s.freedom().with_driver == 0 && r.below.is_none() && r.above.is_none()
        };
        self.solver.as_ref().is_some_and(whole)
    }

    /// Where everything stands at `angle`, degrees.
    pub fn pose(&self, angle: f64) -> Result<Pose, Box<Problem>> {
        match &self.solver {
            Some(s) => {
                let no = |why| Box::new(self.no_pose(&why, Some(angle)));
                s.pose(angle).map_err(no)
            }
            None => Err(Box::new(self.problems.first().cloned().unwrap_or_else(
                || {
                    let m = "Các khớp chưa đủ để giải.";
                    Problem::new(
                        "underconstrained",
                        "motion.joints",
                        m,
                        "Sửa các khớp trước.",
                    )
                },
            ))),
        }
    }

    /// When the driver gets to `angle`, where its speed was said.
    pub fn seconds(&self, angle: f64) -> Option<f64> {
        self.plan.speed.map(|s| (angle - self.plan.from) / s)
    }

    /// One pose, for a program.
    pub fn told(&self, p: &Pose) -> Value {
        let parts: Vec<Value> = self
            .plan
            .mechanism
            .bodies
            .iter()
            .zip(&p.bodies)
            .map(|(b, t)| json!({ "id": b.id, "origin": plain(t.t), "rotation": rows(t) }))
            .collect();
        let joints: Vec<Value> = self
            .plan
            .mechanism
            .joints
            .iter()
            .zip(&p.joints)
            .map(|(j, s)| {
                let mut v = json!({
                    "id": j.id,
                    "residualMm": s.off.mm,
                    "residualDeg": s.off.rad.to_degrees(),
                });
                if let Some(u) = unit(j) {
                    v["value"] = json!(told(j, s.value));
                    v["unit"] = json!(u);
                    v["pastBound"] = json!(told(j, s.past));
                }
                v
            })
            .collect();
        let worst = p.worst();
        let mut out = json!({
            "angle": p.angle,
            "poseHash": pose_hash(&self.content_hash, p.angle),
            "parts": parts,
            "probes": self.probes(p),
            "joints": joints,
            "residualMm": worst.mm,
            "residualDeg": worst.rad.to_degrees(),
            "rotationError": p.squareness(),
            "leastSingularValue": p.least_singular.is_finite().then_some(p.least_singular),
            "limits": if p.within_bounds() { "within" } else { "exceeded" },
        });
        if let Some(s) = self.seconds(p.angle) {
            out["seconds"] = json!(s);
        }
        out
    }

    /// Where the watched points are.
    pub fn probes(&self, p: &Pose) -> Vec<Value> {
        self.plan
            .watched
            .iter()
            .map(|w| {
                let (at, within) = self.watched(p, w);
                let mut v = json!({ "id": w.id, "world": plain(at) });
                if let (Some(b), Some(at)) = (w.within, within) {
                    v["in"] = json!(self.body(b));
                    v["at"] = json!(plain(at));
                }
                v
            })
            .collect()
    }

    /// Where `w` is in the axes of the model, and in those of the part it is to be told in.
    pub fn watched(&self, p: &Pose, w: &Watched) -> (Vec3, Option<Vec3>) {
        let at = p.bodies[w.body].point(w.point);
        let own = |b: usize| p.bodies[b].inverse().point(at);
        (at, w.within.map(own))
    }

    /// Where a joint lies on the part `on`, in the axes of that part, as worked out.
    fn anchor(&self, on: usize, f: &Frame) -> Value {
        json!({
            "on": self.body(on),
            "origin": plain(f.origin),
            "axis": plain(f.z),
            "x": plain(f.x),
        })
    }

    /// What the mechanism is and how it moves: the same for the same model, whenever it is made.
    pub fn facts(&self) -> Value {
        let m = &self.plan.mechanism;
        let joints: Vec<Value> = m
            .joints
            .iter()
            .zip(&self.travels)
            .map(|(j, t)| {
                let mut v = json!({
                    "id": j.id,
                    "type": type_name(j.kind),
                    "between": [self.body(j.a), self.body(j.b)],
                });
                // By the names the sides have where the joint is declared.
                let sides = match j.kind {
                    Joins::Fixed => None,
                    Joins::PinInSlot => Some(["slot", "pin"]),
                    Joins::Revolute | Joins::Prismatic => Some(["base", "moving"]),
                };
                if let Some([a, b]) = sides {
                    v["anchors"] = json!({
                        a: self.anchor(j.a, &j.on_a),
                        b: self.anchor(j.b, &j.on_b),
                    });
                }
                if let Some(u) = unit(j) {
                    let bound = |b: Option<f64>| b.map(|b| told(j, b));
                    v["unit"] = json!(u);
                    v["min"] = json!(bound(j.min));
                    v["max"] = json!(bound(j.max));
                    // The angle of an extreme is known far less sharply than the extreme.
                    let at = |(at, x): (f64, f64)| {
                        json!({ "value": told(j, x), "angle": (at * 1e3).round() / 1e3 })
                    };
                    v["least"] = json!(t.map(|t| at(t.least)));
                    v["most"] = json!(t.map(|t| at(t.most)));
                }
                v
            })
            .collect();
        let ground: Vec<&str> = m
            .bodies
            .iter()
            .filter(|b| b.ground)
            .map(|b| b.id.as_str())
            .collect();
        let regions: Vec<Value> = self
            .plan
            .meant
            .iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "between": c.between.map(|b| self.body(b)),
                    "on": self.body(c.on),
                    "origin": plain(c.origin),
                    "axis": plain(c.axis),
                    "radius": c.radius,
                    "from": c.from,
                    "to": c.to,
                    "depth": c.depth,
                })
            })
            .collect();
        let mut out = json!({
            "solver": VERSION,
            "kinematicSolved": self.is_solved(),
            "ground": ground,
            "driver": {
                "joint": m.joints[m.driver].id,
                "from": self.plan.from,
                "to": self.plan.to,
                "unit": "deg",
                "speedDegPerS": self.plan.speed,
            },
            "joints": joints,
            "contacts": self.plan.meant.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            "regions": regions,
            "physicallyMeasured": false,
        });
        if let Some(s) = &self.solver {
            let f = s.freedom();
            out["placedAngle"] = json!(s.placed_angle());
            out["freedom"] = json!({
                "withoutDriver": f.without_driver,
                "withDriver": f.with_driver,
                "free": self.names(&f.free),
                "unknowns": f.unknowns,
                "equations": f.equations,
                "redundant": f.redundant,
                "redundantAmong": self.names(&f.redundant_in),
            });
            if f.with_driver == 0 {
                let whole = s.reach().whole;
                let round = |a: f64| (a * 1e3).round() / 1e3;
                out["reach"] = json!(whole.map(|(a, b)| [round(a), round(b)]));
            }
        }
        out
    }
}

/// How the figures of a pose are to be read.
pub fn convention() -> Value {
    json!({
        "place": "a point p of a part's own file is at rotation·p + origin, rotation given by rows, in the axes of the model",
        "world": "the axes of the model, in which the parts are placed",
        "at": "the same point in the axes of the part named by “in”",
        "angle": "of the driven joint, degrees, from the x of its base to the x of its moving side, right-handed about its axis; absolute, not counted from the placed pose",
        "travel": "from the origin of the base side to that of the moving side along the axis, or of the pin along the slot's x from the slot's origin, mm; absolute",
        "lengthUnit": "mm",
        "angleUnit": "deg",
        "timeUnit": "s",
        "poseHash": "SHA-256 of the three lines hsa.pose/v1, the contentHash and the angle with nine decimals, each but the last ended by a line feed",
        "seconds": "(angle − from) / speed, only where a speed is declared; it changes no pose",
    })
}

/// How a placed part is moved from where it is placed.
pub fn carried(placed: &Transform, there: &Transform) -> Transform {
    placed.inverse().then(there)
}
