//! Figures of a model: numbers, and trees of a few named operators over numbers and parameters.
//! Every value has a unit, worked out along with it; nothing here is text to be read as a program.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::problem::Problem;

/// The most nodes of one expression, and how deep it may go.
pub const MAX_NODES: usize = 64;
pub const MAX_DEPTH: usize = 12;

/// A unit as powers of a millimetre and of a degree. A pure number has neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unit {
    pub mm: i8,
    pub deg: i8,
}

pub const PURE: Unit = Unit { mm: 0, deg: 0 };
pub const MM: Unit = Unit { mm: 1, deg: 0 };
pub const DEG: Unit = Unit { mm: 0, deg: 1 };

impl std::fmt::Display for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let one = |name: &str, k: i8| match k {
            0 => None,
            1 => Some(name.to_string()),
            k => Some(format!("{name}^{k}")),
        };
        let all: Vec<String> = [one("mm", self.mm), one("deg", self.deg)]
            .into_iter()
            .flatten()
            .collect();
        if all.is_empty() {
            write!(f, "số thuần")
        } else {
            write!(f, "{}", all.join("·"))
        }
    }
}

/// What a figure is for, which says its unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// In millimetres.
    Length,
    /// In degrees.
    Angle,
    /// A whole number, nothing below zero.
    Count,
    /// A number without a unit.
    Number,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Length, Kind::Angle, Kind::Count, Kind::Number];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Length => "length",
            Kind::Angle => "angle",
            Kind::Count => "count",
            Kind::Number => "number",
        }
    }

    pub fn unit(self) -> Unit {
        match self {
            Kind::Length => MM,
            Kind::Angle => DEG,
            Kind::Count | Kind::Number => PURE,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Kind::Length => "mm",
            Kind::Angle => "deg",
            Kind::Count | Kind::Number => "1",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    Abs,
    Min,
    Max,
    Sqrt,
    Sin,
    Cos,
    Tan,
    Atan2,
    Floor,
    Ceil,
    Round,
}

/// Each operator by name, how many operands it takes at least and at most, and what it is.
pub const OPERATORS: [(&str, Op, usize, usize, &str); 16] = [
    ("add", Op::Add, 2, 16, "sum of values of one unit"),
    ("sub", Op::Sub, 2, 2, "first less second, of one unit"),
    ("mul", Op::Mul, 2, 16, "product; the units multiply"),
    ("div", Op::Div, 2, 2, "first by second; the units divide"),
    ("neg", Op::Neg, 1, 1, "the value below zero"),
    ("abs", Op::Abs, 1, 1, "the value without its sign"),
    ("min", Op::Min, 2, 16, "the least, of one unit"),
    ("max", Op::Max, 2, 16, "the greatest, of one unit"),
    (
        "sqrt",
        Op::Sqrt,
        1,
        1,
        "square root; its unit is the root's too",
    ),
    ("sin", Op::Sin, 1, 1, "sine of an angle in degrees"),
    ("cos", Op::Cos, 1, 1, "cosine of an angle in degrees"),
    ("tan", Op::Tan, 1, 1, "tangent of an angle in degrees"),
    (
        "atan2",
        Op::Atan2,
        2,
        2,
        "angle in degrees of [y, x], of one unit",
    ),
    (
        "floor",
        Op::Floor,
        1,
        1,
        "whole number at or below a pure number",
    ),
    (
        "ceil",
        Op::Ceil,
        1,
        1,
        "whole number at or above a pure number",
    ),
    (
        "round",
        Op::Round,
        1,
        1,
        "nearest whole number to a pure number",
    ),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// As the whole of a figure it has the figure's unit; within an operator it is a pure number.
    Number(f64),
    Mm(f64),
    Deg(f64),
    Param(String),
    Of(Op, Vec<Expr>),
}

/// The sine and cosine of `degrees`, exact at every right angle.
pub fn turned(degrees: f64) -> (f64, f64) {
    let quarter = degrees / 90.0;
    if quarter == quarter.round() {
        return match quarter.rem_euclid(4.0) as u8 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    degrees.to_radians().sin_cos()
}

/// `n` as JSON writes it here: a whole number without a point, and nothing without a sign.
pub fn number(n: f64) -> Value {
    if n == n.trunc() && n.abs() < 9.0e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

/// `n` as a sentence for people says it: with a comma, and no more than six digits after it unless it
/// would be nothing then.
pub fn said(n: f64) -> String {
    let cut = format!("{n:.6}");
    let cut = cut.trim_end_matches('0').trim_end_matches('.');
    let nothing = cut.trim_start_matches('-') == "0";
    match (nothing, n == 0.0) {
        (true, true) => "0".into(),
        (true, false) => n.to_string().replace('.', ","),
        _ => cut.replace('.', ","),
    }
}

/// Reads an expression, or says at `path` what is wrong with it. `nodes` counts what was read.
pub fn read(v: &Value, path: &str, nodes: &mut usize) -> Result<Expr, Box<Problem>> {
    let from = *nodes;
    read_at(v, path, nodes, from, 1)
}

fn read_at(
    v: &Value,
    path: &str,
    nodes: &mut usize,
    from: usize,
    depth: usize,
) -> Result<Expr, Box<Problem>> {
    *nodes += 1;
    let no = |code, reason: String, remedy: &str| {
        Err(Box::new(Problem::new(code, path, reason, remedy)))
    };
    if *nodes - from > MAX_NODES || depth > MAX_DEPTH {
        let m = format!("Biểu thức dài quá {MAX_NODES} nút hoặc sâu quá {MAX_DEPTH} tầng.");
        return no("limit_exceeded", m, "Tách bớt ra một tham số dẫn xuất.");
    }
    let plain = |v: &Value| v.as_f64().filter(|n| n.is_finite());
    match v {
        Value::Number(_) => match plain(v) {
            // A minus before nothing is the same figure.
            Some(n) => Ok(Expr::Number(n + 0.0)),
            None => no(
                "not_finite",
                format!("{v} không phải số hữu hạn."),
                "Gửi một số hữu hạn.",
            ),
        },
        Value::Object(o) if o.len() == 1 => {
            let (name, of) = o.iter().next().expect("one entry");
            let literal = |make: fn(f64) -> Expr| match plain(of) {
                Some(n) => Ok(make(n + 0.0)),
                None => no(
                    "type_wrong",
                    format!("“{name}” cần đúng một số, không phải {of}."),
                    "Muốn tính toán hãy dùng toán tử, ví dụ {\"add\": [{\"param\": \"a\"}, {\"mm\": 2}]}.",
                ),
            };
            match name.as_str() {
                "mm" => return literal(Expr::Mm),
                "deg" => return literal(Expr::Deg),
                "param" => {
                    return match of.as_str() {
                        Some(id) => Ok(Expr::Param(id.into())),
                        None => no(
                            "type_wrong",
                            "“param” cần ID của một tham số.".into(),
                            "Ví dụ {\"param\": \"D\"}.",
                        ),
                    };
                }
                _ => {}
            }
            let Some((_, op, least, most, _)) = OPERATORS.iter().find(|o| o.0 == name) else {
                let known: Vec<&str> = OPERATORS.iter().map(|o| o.0).collect();
                return no(
                    "expression_unknown",
                    format!("Không có toán tử “{name}”."),
                    &format!("Dùng được: mm, deg, param, {}.", known.join(", ")),
                );
            };
            let one = std::slice::from_ref(of);
            let operands = match of {
                Value::Array(a) => a.as_slice(),
                _ => one,
            };
            if operands.len() < *least || operands.len() > *most {
                let due = if least == most {
                    format!("đúng {least}")
                } else {
                    format!("từ {least} đến {most}")
                };
                return no(
                    "type_wrong",
                    format!("“{name}” cần {due} toán hạng, nhận {}.", operands.len()),
                    "Gửi đủ toán hạng trong một mảng.",
                );
            }
            let all: Result<Vec<Expr>, _> = operands
                .iter()
                .map(|v| read_at(v, path, nodes, from, depth + 1))
                .collect();
            Ok(Expr::Of(*op, all?))
        }
        _ => no(
            "type_wrong",
            "Cần một số hoặc một biểu thức.".into(),
            "Gửi số, ví dụ 12.5, hoặc đối tượng một khóa như {\"param\": \"D\"} hay {\"div\": [{\"param\": \"D\"}, 2]}.",
        ),
    }
}

/// The parameters by id, each with its value in the unit of its kind.
pub type Values = BTreeMap<String, (f64, Kind)>;

impl Expr {
    pub fn value(&self) -> Value {
        let named =
            |name: &str, v: Value| Value::Object([(name.to_string(), v)].into_iter().collect());
        match self {
            Expr::Number(n) => number(*n),
            Expr::Mm(n) => named("mm", number(*n)),
            Expr::Deg(n) => named("deg", number(*n)),
            Expr::Param(id) => named("param", json!(id)),
            Expr::Of(op, of) => {
                let name = OPERATORS.iter().find(|o| o.1 == *op).expect("listed").0;
                match of.as_slice() {
                    [one] => named(name, one.value()),
                    all => named(name, all.iter().map(Expr::value).collect()),
                }
            }
        }
    }

    pub fn is(&self, n: f64) -> bool {
        *self == Expr::Number(n)
    }

    /// Every parameter it refers to.
    pub fn parameters<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Expr::Param(id) => out.push(id),
            Expr::Of(_, of) => of.iter().for_each(|e| e.parameters(out)),
            _ => {}
        }
    }

    /// Its value and unit. A bare number is a pure one.
    fn worked_out(&self, known: &Values, path: &str) -> Result<(f64, Unit), Box<Problem>> {
        let no = |code, reason: String, remedy: &str| {
            Err(Box::new(Problem::new(code, path, reason, remedy)))
        };
        let (op, of) = match self {
            Expr::Number(n) => return Ok((*n, PURE)),
            Expr::Mm(n) => return Ok((*n, MM)),
            Expr::Deg(n) => return Ok((*n, DEG)),
            Expr::Param(id) => {
                return match known.get(id) {
                    Some((n, kind)) => Ok((*n, kind.unit())),
                    None => no(
                        "reference_missing",
                        format!("Không có tham số “{id}”."),
                        "Khai báo nó trong parameters hoặc sửa lại ID.",
                    ),
                };
            }
            Expr::Of(op, of) => (*op, of),
        };
        let vals: Vec<(f64, Unit)> = of
            .iter()
            .map(|e| e.worked_out(known, path))
            .collect::<Result<_, _>>()?;
        let (a, unit) = vals[0];
        let mixed = |want: Unit| {
            let units: Vec<String> = vals.iter().map(|v| v.1.to_string()).collect();
            Err(Box::new(
                Problem::new(
                    "unit_mismatch",
                    path,
                    format!("Phép tính trộn đơn vị: {}, cần {want}.", units.join(" và ")),
                    "Trong biểu thức số trần là số thuần: ghi độ dài là {\"mm\": 3}, góc là {\"deg\": 13}.",
                )
                .with(json!({ "units": units })),
            ))
        };
        let alike = vals.iter().all(|v| v.1 == unit);
        let (n, unit) = match op {
            Op::Add | Op::Sub | Op::Min | Op::Max | Op::Atan2 if !alike => return mixed(unit),
            Op::Sin | Op::Cos | Op::Tan if unit != DEG => return mixed(DEG),
            Op::Floor | Op::Ceil | Op::Round if unit != PURE => return mixed(PURE),
            Op::Add => (vals.iter().map(|v| v.0).sum(), unit),
            Op::Sub => (a - vals[1].0, unit),
            Op::Min => (vals.iter().fold(f64::INFINITY, |m, v| m.min(v.0)), unit),
            Op::Max => (vals.iter().fold(f64::NEG_INFINITY, |m, v| m.max(v.0)), unit),
            Op::Atan2 => (a.atan2(vals[1].0).to_degrees(), DEG),
            Op::Mul => vals.iter().fold((1.0, PURE), |(n, u), (m, w)| {
                let unit = Unit {
                    mm: u.mm.saturating_add(w.mm),
                    deg: u.deg.saturating_add(w.deg),
                };
                (n * m, unit)
            }),
            Op::Div => {
                let (b, by) = vals[1];
                if b == 0.0 {
                    return no(
                        "expression_undefined",
                        "Phép chia cho 0.".into(),
                        "Kiểm tham số ở mẫu số.",
                    );
                }
                let unit = Unit {
                    mm: unit.mm.saturating_sub(by.mm),
                    deg: unit.deg.saturating_sub(by.deg),
                };
                (a / b, unit)
            }
            Op::Neg => (-a, unit),
            Op::Abs => (a.abs(), unit),
            Op::Sqrt => {
                if a < 0.0 {
                    return no(
                        "expression_undefined",
                        format!("Căn bậc hai của {}.", said(a)),
                        "Kiểm biểu thức trong căn.",
                    );
                }
                if unit.mm % 2 != 0 || unit.deg % 2 != 0 {
                    return no(
                        "unit_mismatch",
                        format!("Căn bậc hai của {unit} không có đơn vị dùng được."),
                        "Trong căn cần một bình phương, ví dụ mm^2.",
                    );
                }
                let half = Unit {
                    mm: unit.mm / 2,
                    deg: unit.deg / 2,
                };
                (a.sqrt(), half)
            }
            Op::Sin => (turned(a).0, PURE),
            Op::Cos => (turned(a).1, PURE),
            Op::Tan => {
                let (s, c) = turned(a);
                if c == 0.0 {
                    return no(
                        "expression_undefined",
                        format!("tan của {}° không xác định.", said(a)),
                        "Dùng góc khác.",
                    );
                }
                (s / c, PURE)
            }
            Op::Floor => (a.floor(), PURE),
            Op::Ceil => (a.ceil(), PURE),
            Op::Round => (a.round(), PURE),
        };
        if n.is_finite() {
            Ok((n + 0.0, unit))
        } else {
            no(
                "not_finite",
                "Biểu thức cho kết quả không hữu hạn.".into(),
                "Kiểm các tham số trong biểu thức.",
            )
        }
    }

    /// Its value as a figure of `kind`, in the unit of that kind.
    pub fn eval(&self, kind: Kind, known: &Values, path: &str) -> Result<f64, Box<Problem>> {
        let (n, unit) = match self {
            Expr::Number(n) => (*n, kind.unit()),
            e => e.worked_out(known, path)?,
        };
        if unit != kind.unit() {
            return Err(Box::new(
                Problem::new(
                    "unit_mismatch",
                    path,
                    format!("Kết quả có đơn vị {unit}, chỗ này cần {}.", kind.unit()),
                    "Sửa biểu thức hoặc kind của tham số cho khớp đơn vị.",
                )
                .with(json!({ "is": unit.to_string(), "needs": kind.symbol() })),
            ));
        }
        if kind == Kind::Count {
            // What a division leaves in the last digits is not a part of a thing.
            let whole = n.round();
            if (n - whole).abs() > 1e-9 || whole < 0.0 {
                return Err(Box::new(Problem::new(
                    "count_not_whole",
                    path,
                    format!("Số lượng ở đây là {}, không phải số nguyên từ 0.", said(n)),
                    "Dùng số nguyên, hoặc floor, ceil, round nếu đúng ý định.",
                )));
            }
            return Ok(whole);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_in_a_sentence_has_a_comma_and_is_never_nothing_by_rounding() {
        for (n, due) in [
            (46.154283, "46,154283"),
            (72.0, "72"),
            (-0.5, "-0,5"),
            (0.0, "0"),
            (360.0 / 7.0, "51,428571"),
            (1000.0, "1000"),
            (0.00000002, "0,00000002"),
        ] {
            assert_eq!(said(n), due);
        }
    }

    fn known() -> Values {
        [
            ("N", (5.0, Kind::Count)),
            ("D", (20.0, Kind::Length)),
            ("a", (30.0, Kind::Angle)),
        ]
        .map(|(id, v)| (id.to_string(), v))
        .into()
    }

    fn told(v: Value, kind: Kind) -> Result<f64, &'static str> {
        let e = read(&v, "p", &mut 0).map_err(|p| p.code)?;
        // What is read is written again as it was.
        assert_eq!(read(&e.value(), "p", &mut 0), Ok(e.clone()));
        e.eval(kind, &known(), "p").map_err(|p| p.code)
    }

    #[test]
    fn a_tree_gives_what_it_says_in_the_unit_of_its_place() {
        use Kind::{Angle, Count, Length, Number};
        let d = || json!({ "param": "D" });
        for (v, kind, due) in [
            (json!(12.5), Length, 12.5),
            (json!(-0.0), Length, 0.0),
            (
                json!({ "div": [{ "deg": 360 }, { "param": "N" }] }),
                Angle,
                72.0,
            ),
            (json!({ "div": [d(), 2] }), Length, 10.0),
            (
                json!({ "add": [d(), { "mm": 3 }, { "neg": { "mm": 1 } }] }),
                Length,
                22.0,
            ),
            (
                json!({ "mul": [d(), { "cos": { "param": "a" } }] }),
                Length,
                20.0 * 0.75f64.sqrt(),
            ),
            (
                json!({ "sqrt": { "mul": [d(), { "mm": 5 }] } }),
                Length,
                10.0,
            ),
            (json!({ "div": [d(), { "mm": 4 }] }), Count, 5.0),
            (
                json!({ "floor": { "div": [d(), { "mm": 7 }] } }),
                Count,
                2.0,
            ),
            (json!({ "atan2": [{ "mm": 3 }, { "mm": 3 }] }), Angle, 45.0),
            (json!({ "sin": { "deg": 180 } }), Number, 0.0),
            (json!({ "max": [d(), { "mm": 30 }] }), Length, 30.0),
            (json!({ "min": [d(), { "mm": 30 }] }), Length, 20.0),
            (
                json!({ "abs": { "sub": [{ "mm": 1 }, d()] } }),
                Length,
                19.0,
            ),
        ] {
            let got = told(v.clone(), kind).unwrap_or_else(|e| panic!("{v}: {e}"));
            assert!((got - due).abs() < 1e-12, "{v}: {got}");
        }
    }

    #[test]
    fn what_makes_no_sense_is_refused_by_its_code() {
        use Kind::{Angle, Count, Length};
        let d = || json!({ "param": "D" });
        for (v, kind, due) in [
            (json!({ "add": [d(), 3] }), Length, "unit_mismatch"),
            (
                json!({ "add": [d(), { "deg": 3 }] }),
                Length,
                "unit_mismatch",
            ),
            (json!({ "mul": [d(), d()] }), Length, "unit_mismatch"),
            (json!({ "param": "a" }), Length, "unit_mismatch"),
            (json!({ "sin": d() }), Kind::Number, "unit_mismatch"),
            (json!({ "sqrt": d() }), Length, "unit_mismatch"),
            (json!({ "floor": d() }), Length, "unit_mismatch"),
            (json!({ "div": [d(), 0] }), Length, "expression_undefined"),
            (
                json!({ "sqrt": { "neg": { "mul": [d(), d()] } } }),
                Length,
                "expression_undefined",
            ),
            (
                json!({ "tan": { "deg": 90 } }),
                Kind::Number,
                "expression_undefined",
            ),
            (json!({ "param": "zz" }), Length, "reference_missing"),
            (
                json!({ "div": [{ "param": "N" }, 2] }),
                Count,
                "count_not_whole",
            ),
            (json!(-1), Count, "count_not_whole"),
            (json!({ "eval": "1+1" }), Length, "expression_unknown"),
            (json!("20"), Length, "type_wrong"),
            (json!(null), Length, "type_wrong"),
            (json!({ "add": [1] }), Length, "type_wrong"),
            (json!({ "sub": [1, 2, 3] }), Length, "type_wrong"),
            (json!({ "mm": { "param": "D" } }), Length, "type_wrong"),
            (
                json!({ "mul": [1e300, 1e300, { "deg": 1 }] }),
                Angle,
                "not_finite",
            ),
        ] {
            assert_eq!(told(v.clone(), kind), Err(due), "{v}");
        }
        let mut deep = json!(1);
        for _ in 0..MAX_DEPTH {
            deep = json!({ "neg": deep });
        }
        assert_eq!(told(deep, Kind::Number), Err("limit_exceeded"));
        let wide = |n: usize| json!({ "add": vec![json!({ "mm": 1 }); n] });
        let much = json!({ "add": vec![wide(16); 4] });
        assert_eq!(told(much, Length), Err("limit_exceeded"));
    }
}
