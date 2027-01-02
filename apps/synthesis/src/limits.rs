//! What a mechanism has to keep to: what the caller says, and what the program takes where nothing
//! was said. Which of the two it was goes with every figure.

use parametric::expr::{number, said};
use parametric::model::MAX_SEGMENTS;
use parametric::problem::Problem;
use serde_json::{Value, json};

/// One figure and whether the caller gave it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said<T> {
    pub is: T,
    pub told: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub cam_diameter: Said<f64>,
    pub cam_thickness: Said<f64>,
    pub roller_radius: Said<[f64; 2]>,
    pub base_radius: Said<[f64; 2]>,
    /// Degrees.
    pub pressure_angle: Said<f64>,
    pub curvature: Said<f64>,
    pub gap: Said<f64>,
    pub play: Said<f64>,
    pub profile: Said<f64>,
    /// Nothing where any size will do.
    pub room: Said<Option<[f64; 3]>>,
}

/// How many mechanisms are tried where nothing is said, and the most that may be asked for.
pub const BUDGET: [usize; 2] = [4000, 20_000];
/// The steps in which the radius of the roller's axis and that of the roller are tried, mm.
pub const STEPS: [f64; 2] = [1.0, 0.5];
/// The most stretches the wall of one cam may have.
pub const STRETCHES: usize = MAX_SEGMENTS - 16;

/// One limit: its name, what it is, its unit, the least and the most it may be told as, and what
/// holds where it is not.
struct Known {
    name: &'static str,
    says: &'static str,
    unit: &'static str,
    range: [f64; 2],
    usual: &'static [f64],
}

const KNOWN: [Known; 10] = [
    Known {
        name: "camDiameterMm",
        says: "đường kính lớn nhất của một cam",
        unit: "mm",
        range: [30.0, 500.0],
        usual: &[200.0],
    },
    Known {
        name: "camThicknessMm",
        says: "bề dày cam",
        unit: "mm",
        range: [4.0, 30.0],
        usual: &[6.0],
    },
    Known {
        name: "rollerRadiusMm",
        says: "bán kính con lăn, ít nhất và nhiều nhất",
        unit: "mm",
        range: [2.0, 20.0],
        usual: &[4.0, 8.0],
    },
    Known {
        name: "baseRadiusMm",
        says: "bán kính nhỏ nhất của đường tâm con lăn, ít nhất và nhiều nhất",
        unit: "mm",
        range: [10.0, 250.0],
        usual: &[15.0, 100.0],
    },
    Known {
        name: "pressureAngleDeg",
        says: "góc áp lực lớn nhất",
        unit: "deg",
        range: [5.0, 60.0],
        usual: &[30.0],
    },
    Known {
        name: "curvatureMm",
        says: "bán kính cong lồi nhỏ nhất của đường lăn",
        unit: "mm",
        range: [0.1, 50.0],
        usual: &[1.0],
    },
    Known {
        name: "gapMm",
        says: "khe giữa các chi tiết đi ngang nhau",
        unit: "mm",
        range: [0.5, 10.0],
        usual: &[1.5],
    },
    Known {
        name: "playMm",
        says: "khe mỗi bên trong ổ trục, dẫn hướng và rãnh",
        unit: "mm",
        range: [0.02, 0.5],
        usual: &[0.1],
    },
    Known {
        name: "profileMm",
        says: "sai lệch tối đa của các cung vẽ so với đường lăn đúng",
        unit: "mm",
        range: [0.0005, 0.05],
        usual: &[0.002],
    },
    Known {
        name: "roomMm",
        says: "hộp chứa cả cụm ở mọi góc: dài X, rộng Y, cao Z",
        unit: "mm",
        range: [20.0, 2000.0],
        usual: &[],
    },
];

impl Limits {
    /// Reads them; `null` and nothing at all are the usual ones.
    pub fn read(v: &Value) -> Result<Limits, Vec<Problem>> {
        let mut wrong = Vec::new();
        let none = serde_json::Map::new();
        let said_all = match v {
            Value::Null => &none,
            Value::Object(o) => o,
            _ => {
                let m = "“limits” cần một đối tượng JSON.";
                let fix = "Ví dụ {\"camDiameterMm\": 90, \"rollerRadiusMm\": [4, 6]}.";
                return Err(vec![Problem::new("type_wrong", "limits", m, fix)]);
            }
        };
        for name in said_all.keys() {
            if !KNOWN.iter().any(|k| k.name == name) {
                let name = cad3d_model::names::one_line(name);
                let m = format!("Không có giới hạn tên “{name}”.");
                let fix = format!("Các tên có: {}.", KNOWN.map(|k| k.name).join(", "));
                wrong.push(Problem::new("field_unknown", "limits", m, fix));
            }
        }
        // As many figures as `count`, going up where there are two.
        let mut of = |name: &str, count: usize| -> Option<(Vec<f64>, bool)> {
            let k = KNOWN.iter().find(|k| k.name == name)?;
            let path = format!("limits.{name}");
            let Some(v) = said_all.get(name).filter(|v| !v.is_null()) else {
                return Some((k.usual.to_vec(), false));
            };
            let all: Option<Vec<f64>> = match v {
                Value::Array(a) if count > 1 => a.iter().map(Value::as_f64).collect(),
                v if count == 1 => v.as_f64().map(|v| vec![v]),
                _ => None,
            };
            let Some(all) = all.filter(|a| a.len() == count && a.iter().all(|v| v.is_finite()))
            else {
                let what = ["một số", "hai số [ít nhất, nhiều nhất]", "ba số [x, y, z]"];
                let m = format!("“{name}” ({}) cần {}.", k.says, what[count - 1]);
                let fix = format!("Đơn vị {}.", k.unit);
                wrong.push(Problem::new("type_wrong", path, m, fix));
                return None;
            };
            let (least, most) = (k.range[0], k.range[1]);
            if all.iter().any(|v| !(least..=most).contains(v)) || count == 2 && all[0] > all[1] {
                let m = format!(
                    "“{name}” là {}: {} không dùng được.",
                    k.says,
                    all.iter()
                        .map(|v| said(*v))
                        .collect::<Vec<_>>()
                        .join(" và ")
                );
                let fix = format!(
                    "Từ {} đến {} {}, số nhỏ trước.",
                    said(least),
                    said(most),
                    k.unit
                );
                let p = Problem::new("out_of_range", path, m, fix);
                wrong.push(p.with(json!({ "is": all, "from": least, "to": most })));
                return None;
            }
            Some((all, true))
        };
        let one = |v: Option<(Vec<f64>, bool)>| v.map(|(v, told)| Said { is: v[0], told });
        let two = |v: Option<(Vec<f64>, bool)>| {
            v.map(|(v, told)| Said {
                is: [v[0], v[1]],
                told,
            })
        };
        let cam_diameter = one(of("camDiameterMm", 1));
        let cam_thickness = one(of("camThicknessMm", 1));
        let roller_radius = two(of("rollerRadiusMm", 2));
        let base_radius = two(of("baseRadiusMm", 2));
        let pressure_angle = one(of("pressureAngleDeg", 1));
        let curvature = one(of("curvatureMm", 1));
        let gap = one(of("gapMm", 1));
        let play = one(of("playMm", 1));
        let profile = one(of("profileMm", 1));
        let room = of("roomMm", 3).map(|(v, told)| Said {
            is: told.then(|| [v[0], v[1], v[2]]),
            told,
        });
        let all = || {
            Some(Limits {
                cam_diameter: cam_diameter?,
                cam_thickness: cam_thickness?,
                roller_radius: roller_radius?,
                base_radius: base_radius?,
                pressure_angle: pressure_angle?,
                curvature: curvature?,
                gap: gap?,
                play: play?,
                profile: profile?,
                room: room?,
            })
        };
        match all() {
            Some(l) if wrong.is_empty() => Ok(l),
            _ => Err(wrong),
        }
    }

    pub fn usual() -> Limits {
        Limits::read(&Value::Null).expect("the usual limits are limits")
    }
}

/// What a program can know of the limits before it sends any.
pub fn known() -> Value {
    let all = KNOWN.iter().map(|k| {
        let usual = match k.usual {
            [] => Value::Null,
            [one] => number(*one),
            many => json!(many.iter().map(|v| number(*v)).collect::<Vec<_>>()),
        };
        let v = json!({
            "says": k.says,
            "unit": k.unit,
            "fromTo": k.range.map(number),
            "usual": usual,
        });
        (k.name.to_string(), v)
    });
    json!({
        "limits": all.collect::<serde_json::Map<_, _>>(),
        "budget": { "usual": BUDGET[0], "most": BUDGET[1] },
        "steps": { "baseRadiusMm": STEPS[0], "rollerRadiusMm": STEPS[1] },
    })
}
