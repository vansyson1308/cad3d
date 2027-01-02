//! How the placed parts of a model are joined and what drives them, as declared, `hsa.motion/v1`: a
//! block of its own in the model. Each joint says where it lies on each of the two parts, in the
//! axes of that part, so moving the whole assembly changes none of them. This reads and writes the
//! block; what comes of it is worked out in [`crate::moving`].

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::expr::Expr;
use crate::model::{Fields, Out, Reader, each, join, point, way, zero};

pub const SCHEMA: &str = "hsa.motion/v1";

/// The most a model may have of each.
pub const MAX_JOINTS: usize = 64;
pub const MAX_PROBES: usize = 64;
pub const MAX_CONTACTS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub title: Option<String>,
    /// The placed parts that stand still, where they are placed.
    pub ground: Vec<String>,
    pub joints: BTreeMap<String, Joint>,
    pub driver: Driver,
    pub probes: BTreeMap<String, Probe>,
    pub contacts: BTreeMap<String, Contact>,
}

/// Where a joint lies on one part, in that part's axes: a point, the joint's axis, and the way its
/// angle or travel is counted from.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    /// A placed part: an occurrence's id, or that of one of its copies.
    pub on: String,
    pub origin: [Expr; 3],
    pub axis: [Expr; 3],
    pub x: [Expr; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub title: Option<String>,
    pub op: JointOp,
    /// The bounds of its angle or travel.
    pub min: Option<Expr>,
    pub max: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum JointOp {
    /// `moving` stays to `base` as both are placed.
    Fixed { base: String, moving: String },
    /// `moving` turns about the axis: the angle runs from the x of `base` to the x of `moving`.
    Revolute { base: Side, moving: Side },
    /// `moving` slides along the axis: the travel runs from the origin of `base` to that of `moving`.
    Prismatic { base: Side, moving: Side },
    /// The axis of `pin` stays on the middle line of `slot`, which runs along the slot's x: the
    /// travel runs from the slot's origin. Both parts move in planes across the slot's axis.
    PinInSlot { pin: Side, slot: Side },
    /// The round `roller` of this radius rests on the outer wall of `cam`, read from its solid at
    /// the height of the cam side's origin. The value is how far the roller's axis is from that of
    /// the cam side. `steepest` is the largest pressure angle that is wanted, degrees.
    CamRoller {
        cam: Side,
        roller: Side,
        radius: Expr,
        steepest: Option<Expr>,
    },
    /// The origin of `point` stays in the plane through the origin of `plane` square to its axis.
    PointOnPlane { point: Side, plane: Side },
}

/// What presses the two parts of a cam and roller, or of a point and its plane, together: nothing
/// that is modelled. It is written down so that it is never taken for granted unsaid.
pub const KEPT: &str = "ideal_return";
/// The largest pressure angle where none is said, degrees: a usual one for followers that slide.
/// R. L. Norton, *Cam Design and Manufacturing Handbook*, 2nd ed., 2009, sec. 7.2.
pub const STEEPEST: f64 = 30.0;

/// The one joint that is driven, and from where to where.
#[derive(Clone, Debug, PartialEq)]
pub struct Driver {
    pub joint: String,
    pub from: Expr,
    pub to: Expr,
    /// Degrees in a second, where it was said. It gives each angle its time and changes no pose.
    pub speed: Option<Expr>,
    /// The shaft goes round and round: `from` and `to` are one pose, a turn apart.
    pub endless: bool,
}

/// A point of one part that is to be told of, in the axes of another where one is named.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub title: Option<String>,
    pub on: String,
    pub point: [Expr; 3],
    pub within: Option<String>,
}

/// Where two parts are meant to touch: a cylinder in the axes of one of them. What lies in it may
/// touch and share no room; everything outside it is held apart as anywhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub title: Option<String>,
    pub between: [String; 2],
    pub on: String,
    pub origin: [Expr; 3],
    pub axis: [Expr; 3],
    pub radius: Expr,
    pub from: Expr,
    pub to: Expr,
    /// How deep one could still be in the other, unseen, for the contact to count as shown, mm.
    pub depth: Expr,
}

/// See [`Contact::depth`].
pub const DEPTH: f64 = 0.02;

impl JointOp {
    pub fn name(&self) -> &'static str {
        match self {
            JointOp::Fixed { .. } => "fixed",
            JointOp::Revolute { .. } => "revolute",
            JointOp::Prismatic { .. } => "prismatic",
            JointOp::PinInSlot { .. } => "pin_in_slot",
            JointOp::CamRoller { .. } => "cam_roller",
            JointOp::PointOnPlane { .. } => "point_on_plane",
        }
    }

    /// The two parts it joins, the one its angle or travel is counted on first.
    pub fn parts(&self) -> [&str; 2] {
        match self {
            JointOp::Fixed { base, moving } => [base, moving],
            JointOp::Revolute { base, moving } | JointOp::Prismatic { base, moving } => {
                [&base.on, &moving.on]
            }
            JointOp::PinInSlot { pin, slot } => [&slot.on, &pin.on],
            JointOp::CamRoller { cam, roller, .. } => [&cam.on, &roller.on],
            JointOp::PointOnPlane { point, plane } => [&plane.on, &point.on],
        }
    }

    /// The names of its two sides and what they say, but for a fixed one.
    pub fn sides(&self) -> Vec<(&'static str, &Side)> {
        match self {
            JointOp::Fixed { .. } => Vec::new(),
            JointOp::Revolute { base, moving } | JointOp::Prismatic { base, moving } => {
                vec![("base", base), ("moving", moving)]
            }
            JointOp::PinInSlot { pin, slot } => vec![("pin", pin), ("slot", slot)],
            JointOp::CamRoller { cam, roller, .. } => vec![("cam", cam), ("roller", roller)],
            JointOp::PointOnPlane { point, plane } => vec![("plane", plane), ("point", point)],
        }
    }
}

impl Motion {
    pub(crate) fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Motion> {
        let known = [
            "schema", "title", "ground", "joints", "driver", "probes", "contacts",
        ];
        let o = r.object(v, path, &known)?;
        r.versioned(o, path, SCHEMA)?;
        let title = r.title(o, path);
        let ground = r.placed_list(o, path, "ground");
        let joints = r.each(o, path, "joints", MAX_JOINTS, Joint::read);
        let driver = r
            .field(o, path, "driver")
            .and_then(|v| Driver::read(r, v, &join(path, "driver")));
        let probes = match o.get("probes") {
            None => Some(BTreeMap::new()),
            Some(_) => r.each(o, path, "probes", MAX_PROBES, Probe::read),
        };
        let contacts = match o.get("contacts") {
            None => Some(BTreeMap::new()),
            Some(_) => r.each(o, path, "contacts", MAX_CONTACTS, Contact::read),
        };
        Some(Motion {
            title,
            ground: ground?,
            joints: joints?,
            driver: driver?,
            probes: probes?,
            contacts: contacts?,
        })
    }

    pub(crate) fn value(&self) -> Value {
        Out::new()
            .put("schema", json!(SCHEMA))
            .title(&self.title)
            .put("ground", json!(self.ground))
            .put("joints", each(&self.joints, Joint::value))
            .put("driver", self.driver.value())
            .may(
                "probes",
                (!self.probes.is_empty()).then(|| each(&self.probes, Probe::value)),
            )
            .may(
                "contacts",
                (!self.contacts.is_empty()).then(|| each(&self.contacts, Contact::value)),
            )
            .done()
    }

    pub(crate) fn expressions(&self) -> Vec<&Expr> {
        let mut out = Vec::new();
        for j in self.joints.values() {
            for (_, s) in j.op.sides() {
                out.extend(s.origin.iter().chain(&s.axis).chain(&s.x));
            }
            if let JointOp::CamRoller {
                radius, steepest, ..
            } = &j.op
            {
                out.push(radius);
                out.extend(steepest);
            }
            out.extend(j.min.iter().chain(&j.max));
        }
        out.extend([&self.driver.from, &self.driver.to]);
        out.extend(&self.driver.speed);
        out.extend(self.probes.values().flat_map(|p| &p.point));
        for c in self.contacts.values() {
            out.extend(c.origin.iter().chain(&c.axis));
            out.extend([&c.radius, &c.from, &c.to, &c.depth]);
        }
        out
    }
}

impl Side {
    fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Side> {
        let o = r.object(v, path, &["on", "origin", "axis", "x"])?;
        let on = r.text(o, path, "on");
        let origin = r.point_or(o, path, "origin", way(0.0, 0.0, 0.0));
        let axis = r.point_or(o, path, "axis", way(0.0, 0.0, 1.0));
        let x = r.point_or(o, path, "x", way(1.0, 0.0, 0.0));
        Some(Side {
            on: on?,
            origin: origin?,
            axis: axis?,
            x: x?,
        })
    }

    fn value(&self) -> Value {
        let may = |p: &[Expr; 3], plain: [Expr; 3]| (*p != plain).then(|| point(p));
        Out::new()
            .put("on", json!(self.on))
            .may("origin", may(&self.origin, way(0.0, 0.0, 0.0)))
            .may("axis", may(&self.axis, way(0.0, 0.0, 1.0)))
            .may("x", may(&self.x, way(1.0, 0.0, 0.0)))
            .done()
    }
}

/// The expression `name`, where it is there.
fn may(r: &mut Reader, o: Fields, path: &str, name: &str) -> Option<Option<Expr>> {
    match o.get(name) {
        None => Some(None),
        Some(v) => r.expr(v, &join(path, name)).map(Some),
    }
}

/// What presses the two together has to be said, and there is one word for it.
fn kept(r: &mut Reader, o: Fields, path: &str) -> Option<()> {
    let said = r.text(o, path, "kept")?;
    if said == KEPT {
        return Some(());
    }
    let m = format!(
        "“{}” chưa được hỗ trợ.",
        cad3d_model::names::one_line(&said)
    );
    let fix = "Ghi \"kept\": \"ideal_return\": có gì đó luôn ép hai chi tiết vào nhau. Mô hình không tính lực, nên đây là giả thiết và được ghi lại.";
    r.no("schema_unsupported", &join(path, "kept"), m, fix);
    None
}

impl Joint {
    fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Joint> {
        let kind = v.get("type").and_then(Value::as_str);
        let known: &[&str] = match kind {
            Some("fixed") => &["type", "title", "base", "moving"],
            Some("revolute" | "prismatic") => &["type", "title", "base", "moving", "min", "max"],
            Some("pin_in_slot") => &["type", "title", "pin", "slot", "min", "max"],
            Some("cam_roller") => &[
                "type",
                "title",
                "cam",
                "roller",
                "radius",
                "kept",
                "maxPressureAngle",
                "min",
                "max",
            ],
            Some("point_on_plane") => &["type", "title", "point", "plane", "kept"],
            _ => {
                let m = match kind {
                    Some(k) => {
                        format!("Không có loại khớp “{}”.", cad3d_model::names::one_line(k))
                    }
                    None => "Khớp cần trường “type”.".into(),
                };
                let fix =
                    "Dùng fixed, revolute, prismatic, pin_in_slot, cam_roller hoặc point_on_plane.";
                r.no("joint_unknown", &join(path, "type"), m, fix);
                return None;
            }
        };
        let o = r.object(v, path, known)?;
        let title = r.title(o, path);
        let mut side = |name: &str| {
            r.field(o, path, name)
                .and_then(|v| Side::read(r, v, &join(path, name)))
        };
        let op = match kind? {
            "revolute" => {
                let (base, moving) = (side("base"), side("moving"));
                JointOp::Revolute {
                    base: base?,
                    moving: moving?,
                }
            }
            "prismatic" => {
                let (base, moving) = (side("base"), side("moving"));
                JointOp::Prismatic {
                    base: base?,
                    moving: moving?,
                }
            }
            "pin_in_slot" => {
                let (pin, slot) = (side("pin"), side("slot"));
                JointOp::PinInSlot {
                    pin: pin?,
                    slot: slot?,
                }
            }
            "cam_roller" => {
                let (cam, roller) = (side("cam"), side("roller"));
                let radius = r.expr_field(o, path, "radius");
                let steepest = may(r, o, path, "maxPressureAngle");
                kept(r, o, path)?;
                JointOp::CamRoller {
                    cam: cam?,
                    roller: roller?,
                    radius: radius?,
                    steepest: steepest?,
                }
            }
            "point_on_plane" => {
                let (point, plane) = (side("point"), side("plane"));
                kept(r, o, path)?;
                JointOp::PointOnPlane {
                    point: point?,
                    plane: plane?,
                }
            }
            _ => {
                let mut on = |name: &str| {
                    let v = r.field(o, path, name)?;
                    let at = join(path, name);
                    let s = r.object(v, &at, &["on"])?;
                    r.text(s, &at, "on")
                };
                let (base, moving) = (on("base"), on("moving"));
                JointOp::Fixed {
                    base: base?,
                    moving: moving?,
                }
            }
        };
        let (min, max) = (may(r, o, path, "min"), may(r, o, path, "max"));
        Some(Joint {
            title,
            op,
            min: min?,
            max: max?,
        })
    }

    fn value(&self) -> Value {
        let out = Out::new()
            .title(&self.title)
            .put("type", json!(self.op.name()));
        let out = match &self.op {
            JointOp::Fixed { base, moving } => out
                .put("base", json!({ "on": base }))
                .put("moving", json!({ "on": moving })),
            op => op
                .sides()
                .into_iter()
                .fold(out, |out, (name, s)| out.put(name, s.value())),
        };
        let out = match &self.op {
            JointOp::CamRoller {
                radius, steepest, ..
            } => out
                .put("radius", radius.value())
                .put("kept", json!(KEPT))
                .may("maxPressureAngle", steepest.as_ref().map(Expr::value)),
            JointOp::PointOnPlane { .. } => out.put("kept", json!(KEPT)),
            _ => out,
        };
        out.may("min", self.min.as_ref().map(Expr::value))
            .may("max", self.max.as_ref().map(Expr::value))
            .done()
    }
}

impl Driver {
    fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Driver> {
        let o = r.object(v, path, &["joint", "from", "to", "speed", "endless"])?;
        let joint = r.text(o, path, "joint");
        let from = r.expr_field(o, path, "from");
        let to = r.expr_field(o, path, "to");
        let speed = may(r, o, path, "speed");
        let endless = match o.get("endless") {
            None => Some(false),
            Some(Value::Bool(b)) => Some(*b),
            Some(_) => {
                let m = "“endless” là true hoặc false.".to_string();
                r.no(
                    "type_wrong",
                    &join(path, "endless"),
                    m,
                    "Bỏ trường này nếu trục không quay liên tục.",
                );
                None
            }
        };
        Some(Driver {
            joint: joint?,
            from: from?,
            to: to?,
            speed: speed?,
            endless: endless?,
        })
    }

    fn value(&self) -> Value {
        Out::new()
            .put("joint", json!(self.joint))
            .put("from", self.from.value())
            .put("to", self.to.value())
            .may("speed", self.speed.as_ref().map(Expr::value))
            .may("endless", self.endless.then_some(json!(true)))
            .done()
    }
}

impl Probe {
    fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Probe> {
        let o = r.object(v, path, &["title", "on", "point", "in"])?;
        let title = r.title(o, path);
        let on = r.text(o, path, "on");
        let point = r.point_or(o, path, "point", way(0.0, 0.0, 0.0));
        let within = match o.get("in") {
            None => Some(None),
            Some(_) => r.text(o, path, "in").map(Some),
        };
        Some(Probe {
            title,
            on: on?,
            point: point?,
            within: within?,
        })
    }

    fn value(&self) -> Value {
        Out::new()
            .title(&self.title)
            .put("on", json!(self.on))
            .may(
                "point",
                (self.point != way(0.0, 0.0, 0.0)).then(|| point(&self.point)),
            )
            .may("in", self.within.as_ref().map(|w| json!(w)))
            .done()
    }
}

impl Contact {
    fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Contact> {
        let o = r.object(v, path, &["title", "between", "region", "depth"])?;
        let title = r.title(o, path);
        let between = r.placed_list(o, path, "between");
        let at = join(path, "between");
        let between: Option<[String; 2]> = between.and_then(|b| match b.try_into() {
            Ok(two) => Some(two),
            Err(_) => {
                let m = "“between” cần đúng hai chi tiết được đặt.".to_string();
                r.no("type_wrong", &at, m, "Ví dụ [\"truc\", \"o_do\"].");
                None
            }
        });
        let depth = r.expr_or(o, path, "depth", DEPTH);
        let region = r.field(o, path, "region")?;
        let at = join(path, "region");
        let g = r.object(
            region,
            &at,
            &["on", "origin", "axis", "radius", "from", "to"],
        )?;
        let on = r.text(g, &at, "on");
        let origin = r.point_or(g, &at, "origin", way(0.0, 0.0, 0.0));
        let axis = r.point_or(g, &at, "axis", way(0.0, 0.0, 1.0));
        let radius = r.expr_field(g, &at, "radius");
        let from = r.expr_field(g, &at, "from");
        let to = r.expr_field(g, &at, "to");
        Some(Contact {
            title,
            between: between?,
            on: on?,
            origin: origin?,
            axis: axis?,
            radius: radius?,
            from: from?,
            to: to?,
            depth: depth?,
        })
    }

    fn value(&self) -> Value {
        let region = Out::new()
            .put("on", json!(self.on))
            .may(
                "origin",
                (self.origin != [zero(), zero(), zero()]).then(|| point(&self.origin)),
            )
            .may(
                "axis",
                (self.axis != way(0.0, 0.0, 1.0)).then(|| point(&self.axis)),
            )
            .put("radius", self.radius.value())
            .put("from", self.from.value())
            .put("to", self.to.value());
        Out::new()
            .title(&self.title)
            .put("between", json!(self.between))
            .put("region", region.done())
            .may("depth", (!self.depth.is(DEPTH)).then(|| self.depth.value()))
            .done()
    }
}
