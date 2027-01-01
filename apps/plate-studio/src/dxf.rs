//! The plate's drawing for a cutter: DXF release 12 text, 1:1 in millimetres, seen from +Z on the
//! origin and axes of the STEP file. One closed outline and a circle for each hole, either kind on
//! a layer of its own, and nothing else that a machine could take for a cut.
//!
//! What is written is read back as geometry and held to the figures of the project. The reader
//! shares the names below with the writer, and nothing more.

use std::fmt::{Display, Write};

use crate::kernel::LENGTH_TOLERANCE;
use crate::model::{Hole, Plate, UNIT, length};
use crate::num;

/// Release 12, by the name later releases have for it.
pub const VERSION: &str = "AC1009";
/// The layer of the outline. Release 12 takes capitals, digits, `$`, `-` and `_` in a name.
pub const OUTLINE: &str = "OUTLINE";
/// The layer of the holes.
pub const HOLES: &str = "HOLES";

const SECTIONS: [&str; 3] = ["HEADER", "TABLES", "ENTITIES"];
const SOLID_LINE: &str = "CONTINUOUS";
/// That line type, with no dashes.
const LINE_TYPE: [(i32, &str); 6] = [
    (2, SOLID_LINE),
    (70, "0"),
    (3, "Solid line"),
    (72, "65"),
    (73, "0"),
    (40, "0"),
];
/// What the header must say: millimetres, metric measurement. Release 12 itself has no word for the
/// unit, these are from later ones. Readers that ask for a unit take them from a file of any
/// release, and there are some that read inches where they find neither. The release is left out: a
/// file that names none is one of release 12 or older.
const HEADER: [(&str, i32, &str); 2] = [("$INSUNITS", 70, "4"), ("$MEASUREMENT", 70, "1")];
/// The release as the first builds named it, which a file may still do.
const RELEASE: (&str, i32, &str) = ("$ACADVER", 1, VERSION);
/// The layers, each with its colour: a program may sort its cuts by either.
const LAYERS: [(&str, &str); 2] = [(OUTLINE, "7"), (HOLES, "1")];

/// The drawing of a plate with these holes.
pub fn write(plate: &Plate, holes: &[Hole]) -> String {
    let mut s = String::new();
    // Lines end as in the DOS files of this release: a reader as old may want that, others take
    // both. A number is the shortest decimal that reads back as the same one, as Rust writes it.
    let mut put = |code: i32, value: &dyn Display| {
        let _ = write!(s, "{code:>3}\r\n{value}\r\n");
    };
    put(999, &format_args!("Plate Studio, unit {UNIT}, scale 1:1"));
    put(0, &"SECTION");
    put(2, &"HEADER");
    for (name, code, value) in HEADER {
        put(9, &name);
        put(code, &value);
    }
    put(0, &"ENDSEC");

    put(0, &"SECTION");
    put(2, &"TABLES");
    put(0, &"TABLE");
    put(2, &"LTYPE");
    put(70, &1);
    put(0, &"LTYPE");
    for (code, value) in LINE_TYPE {
        put(code, &value);
    }
    put(0, &"ENDTAB");
    put(0, &"TABLE");
    put(2, &"LAYER");
    put(70, &2);
    for (name, colour) in LAYERS {
        put(0, &"LAYER");
        put(2, &name);
        put(70, &0);
        put(62, &colour);
        put(6, &SOLID_LINE);
    }
    put(0, &"ENDTAB");
    put(0, &"ENDSEC");

    put(0, &"SECTION");
    put(2, &"ENTITIES");
    put(0, &"POLYLINE");
    put(8, &OUTLINE);
    put(66, &1);
    put(10, &0);
    put(20, &0);
    put(30, &0);
    put(70, &1);
    // In turn, counter-clockwise.
    let (x, y) = (plate.width / 2.0, plate.height / 2.0);
    for (x, y) in [(-x, -y), (x, -y), (x, y), (-x, y)] {
        put(0, &"VERTEX");
        put(8, &OUTLINE);
        put(10, &x);
        put(20, &y);
        put(30, &0);
    }
    put(0, &"SEQEND");
    put(8, &OUTLINE);
    for h in holes {
        put(0, &"CIRCLE");
        put(8, &HOLES);
        put(10, &h.x);
        put(20, &h.y);
        put(30, &0);
        put(40, &h.r());
    }
    put(0, &"ENDSEC");
    put(0, &"EOF");
    s
}

/// What a group 0 names, with the groups that follow it up to the next.
struct Record<'a> {
    kind: &'a str,
    line: usize,
    groups: Vec<(i32, &'a str)>,
}

struct Layer<'a> {
    name: &'a str,
    colour: &'a str,
    /// On, thawed, unlocked and drawn solid.
    plain: bool,
}

struct Outline<'a> {
    layer: &'a str,
    flags: f64,
    corners: Vec<[f64; 2]>,
}

struct Circle<'a> {
    layer: &'a str,
    at: [f64; 2],
    r: f64,
}

/// What a file draws, as far as the reader knows how to read it.
struct Drawing<'a> {
    /// The variables of the header, each with the code of its value and the value.
    variables: Vec<(&'a str, (i32, &'a str))>,
    layers: Vec<Layer<'a>>,
    outlines: Vec<Outline<'a>>,
    circles: Vec<Circle<'a>>,
}

/// A name out of a file, as much of it as a message should hold.
fn quoted(name: &str) -> String {
    name.chars().take(32).flat_map(char::escape_debug).collect()
}

fn records(text: &str) -> Result<Vec<Record<'_>>, String> {
    let mut out: Vec<Record> = Vec::new();
    // Many programs end a line at a return alone, and would read more of it than one line.
    let odd = |l: &str| l.contains(|c: char| c.is_control());
    if let Some(k) = text.lines().position(odd) {
        return Err(format!("dòng {} có ký tự điều khiển", k + 1));
    }
    let mut lines = text.lines().zip(1..);
    while let Some((code, line)) = lines.next() {
        let code: i32 = code
            .trim()
            .parse()
            .map_err(|_| format!("dòng {line} không phải mã nhóm"))?;
        let (value, _) = lines
            .next()
            .ok_or_else(|| format!("tệp đứt sau dòng {line}"))?;
        match (code, out.last_mut()) {
            // A comment, wherever it stands.
            (999, _) => {}
            (0, _) => out.push(Record {
                kind: value,
                line,
                groups: Vec::new(),
            }),
            (_, Some(r)) => r.groups.push((code, value)),
            (_, None) => return Err(format!("dòng {line} không thuộc phần nào")),
        }
    }
    Ok(out)
}

impl<'a> Record<'a> {
    /// Why this record is not to be trusted.
    fn fault(&self, what: String) -> String {
        format!("{} ở dòng {} {what}", quoted(self.kind), self.line)
    }

    /// The value of this code, which must be there once: of two, another program may take the other.
    fn one(&self, code: i32) -> Result<&'a str, String> {
        let mut all = self.groups.iter().filter(|g| g.0 == code);
        match (all.next(), all.next()) {
            (Some(g), None) => Ok(g.1),
            (None, _) => Err(self.fault(format!("thiếu mã nhóm {code}"))),
            _ => Err(self.fault(format!("lặp mã nhóm {code}"))),
        }
    }

    /// Fails where there is a group of any other code.
    fn only(&self, codes: &[i32]) -> Result<(), String> {
        match self.groups.iter().find(|g| !codes.contains(&g.0)) {
            Some((code, _)) => Err(self.fault(format!("có mã nhóm {code} lạ"))),
            None => Ok(()),
        }
    }

    /// The layer of an entity and its figures of these codes. Any other group could bend, tilt or
    /// thicken what the figures say, so there may be none.
    fn entity<const N: usize>(&self, codes: [i32; N]) -> Result<(&'a str, [f64; N]), String> {
        let layer = self.one(8)?;
        let mut figures = [0.0; N];
        for (figure, code) in figures.iter_mut().zip(codes) {
            *figure = self
                .one(code)?
                .parse()
                .ok()
                .filter(|v: &f64| v.is_finite())
                .ok_or_else(|| self.fault(format!("có mã nhóm {code} không phải số")))?;
        }
        self.only(&[&[8], &codes[..]].concat())?;
        Ok((layer, figures))
    }

    /// The same of an entity that lies in the plane z = 0, its z the last of the figures.
    fn flat<const N: usize>(&self, codes: [i32; N]) -> Result<(&'a str, [f64; N]), String> {
        let (layer, figures) = self.entity(codes)?;
        match figures.last() {
            Some(z) if z.abs() > LENGTH_TOLERANCE => Err(format!(
                "{} ở dòng {} nằm ở z = {}, cần z = 0",
                self.kind,
                self.line,
                num::dim(*z)
            )),
            _ => Ok((layer, figures)),
        }
    }
}

fn read(text: &str) -> Result<Drawing<'_>, String> {
    let all = records(text)?;
    let Some((end, body)) = all.split_last().filter(|(end, _)| end.kind == "EOF") else {
        return Err("tệp không kết thúc bằng EOF".into());
    };
    if !end.groups.is_empty() {
        return Err("còn dữ liệu sau EOF".into());
    }
    for r in all
        .iter()
        .filter(|r| ["ENDTAB", "ENDSEC"].contains(&r.kind))
    {
        r.only(&[])?;
    }
    let sections: Vec<&[Record]> = body.split(|r| r.kind == "ENDSEC").collect();
    let [header, tables, entities, []] = sections[..] else {
        return Err(format!(
            "các phần của tệp không phải {}",
            SECTIONS.join(", ")
        ));
    };
    for (section, name) in [header, tables, entities].into_iter().zip(SECTIONS) {
        let named = |r: &&Record| r.kind == "SECTION" && r.groups.first() == Some(&(2, name));
        // Only the header has more in the record that names it.
        if !(section.first().filter(named)).is_some_and(|r| name == "HEADER" || r.groups.len() == 1)
        {
            return Err(format!("không thấy phần {name} ở đúng chỗ"));
        }
    }
    if let Some(r) = header.get(1) {
        return Err(format!("phần HEADER có {}", quoted(r.kind)));
    }
    let variables = header[0].groups[1..].chunks(2).map(|v| match v {
        [(9, name), value] => Ok((*name, *value)),
        _ => Err("phần HEADER không phải từng biến một, mỗi biến một giá trị".to_string()),
    });
    let variables = variables.collect::<Result<_, _>>()?;

    let mut layers = Vec::new();
    let mut table = None;
    for r in &tables[1..] {
        match (table, r.kind) {
            (None, "TABLE") => {
                r.only(&[2, 70])?;
                if r.one(70)?.parse::<u16>().is_err() {
                    return Err(r.fault("có mã nhóm 70 không phải số".into()));
                }
                table = Some(r.one(2)?);
            }
            (Some(_), "ENDTAB") => table = None,
            // A line type can be given dashes under any name.
            (Some("LTYPE"), "LTYPE") if r.groups == LINE_TYPE => {}
            (Some("LTYPE"), "LTYPE") => {
                return Err(format!("kiểu nét ở dòng {} không phải nét liền", r.line));
            }
            (Some("LAYER"), "LAYER") => {
                r.only(&[2, 70, 62, 6])?;
                layers.push(Layer {
                    name: r.one(2)?,
                    colour: r.one(62)?,
                    plain: r.one(70)? == "0" && r.one(6)? == SOLID_LINE,
                });
            }
            (_, other) => {
                return Err(format!(
                    "phần TABLES có {} ở dòng {}",
                    quoted(other),
                    r.line
                ));
            }
        }
    }
    if table.is_some() {
        return Err("phần TABLES có bảng không có ENDTAB".into());
    }

    let (mut outlines, mut circles) = (Vec::new(), Vec::new());
    let mut rest = entities[1..].iter().peekable();
    while let Some(r) = rest.next() {
        match r.kind {
            "CIRCLE" => {
                let (layer, [x, y, radius, _]) = r.flat([10, 20, 40, 30])?;
                circles.push(Circle {
                    layer,
                    at: [x, y],
                    r: radius,
                });
            }
            "POLYLINE" => {
                let (layer, [flags, follow, x, y, _]) = r.flat([70, 66, 10, 20, 30])?;
                // Its corners follow. The point of its own stands for none of them.
                if [x, y] != [0.0; 2] {
                    return Err(r.fault("lệch khỏi gốc".into()));
                }
                if follow != 1.0 {
                    return Err(format!("vòng bao ở dòng {} không báo có đỉnh", r.line));
                }
                let mut corners = Vec::new();
                while let Some(v) = rest.next_if(|v| v.kind == "VERTEX") {
                    let (on, [x, y, _]) = v.flat([10, 20, 30])?;
                    if on != layer {
                        return Err(format!("đỉnh ở dòng {} khác lớp với vòng bao", v.line));
                    }
                    corners.push([x, y]);
                }
                let Some(end) = rest.next_if(|v| v.kind == "SEQEND") else {
                    return Err(format!("vòng bao ở dòng {} không có SEQEND", r.line));
                };
                end.entity([])?;
                outlines.push(Outline {
                    layer,
                    flags,
                    corners,
                });
            }
            other => {
                return Err(format!(
                    "có {} ở dòng {}, bản vẽ chỉ được có vòng bao và vòng tròn",
                    quoted(other),
                    r.line
                ));
            }
        }
    }
    Ok(Drawing {
        variables,
        layers,
        outlines,
        circles,
    })
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    length(a[0] - b[0], a[1] - b[1]) <= LENGTH_TOLERANCE
}

fn place([x, y]: [f64; 2]) -> String {
    format!("({}; {})", num::dim(x), num::dim(y))
}

/// What is off about the outline of `plate`.
fn off_outline(o: &Outline, plate: &Plate, wrong: &mut Vec<String>) {
    if o.layer != OUTLINE {
        wrong.push(format!(
            "vòng bao nằm ở lớp {}, cần {OUTLINE}",
            quoted(o.layer)
        ));
    }
    if o.flags == 0.0 {
        wrong.push("vòng bao để hở".into());
    } else if o.flags != 1.0 {
        wrong.push(format!("vòng bao có cờ {} lạ", o.flags));
    }
    let want = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]
        .map(|[x, y]| [x * plate.width, y * plate.height]);
    let missing = want
        .iter()
        .filter(|w| !o.corners.iter().any(|c| near(*c, **w)));
    let before = wrong.len();
    wrong.extend(missing.map(|w| format!("vòng bao không có góc {}", place(*w))));
    // From any corner on, and either way round.
    let round =
        |from: usize, step: usize| (0..4).all(|k| near(o.corners[k], want[(from + k * step) % 4]));
    if wrong.len() == before
        && !(o.corners.len() == 4 && (0..4).any(|from| round(from, 1) || round(from, 3)))
    {
        wrong.push("vòng bao không đi thẳng qua bốn góc của tấm".into());
    }
}

/// Reads the drawing `text` and holds it to the plate and its holes: the unit, the two layers, one
/// closed outline round the four corners, and each hole's circle by its centre and radius.
pub fn verify(text: &str, plate: &Plate, holes: &[Hole]) -> Result<(), Vec<String>> {
    let d = read(text).map_err(|why| vec![why])?;
    let mut wrong = Vec::new();
    for (name, code, want) in HEADER.into_iter().chain([RELEASE]) {
        let mut said = d.variables.iter().filter(|v| v.0 == name).map(|v| v.1);
        let right = match (said.next(), said.next()) {
            (None, _) => name == RELEASE.0,
            (one, None) => one == Some((code, want)),
            _ => false,
        };
        if !right {
            wrong.push(format!("{name} không phải {want}"));
        }
    }
    let known = |name: &str| HEADER.iter().chain([&RELEASE]).any(|v| v.0 == name);
    if let Some((name, _)) = d.variables.iter().find(|v| !known(v.0)) {
        wrong.push(format!("phần HEADER có biến {} lạ", quoted(name)));
    }
    for (name, colour) in LAYERS {
        let mut of = d.layers.iter().filter(|l| l.name == name);
        match (of.next(), of.next()) {
            (Some(l), None) if l.plain && l.colour == colour => {}
            (Some(_), None) => wrong.push(format!(
                "lớp {name} bị tắt, bị khóa, sai màu hoặc không phải nét liền"
            )),
            (None, _) => wrong.push(format!("thiếu lớp {name}")),
            _ => wrong.push(format!("lớp {name} khai nhiều lần")),
        }
    }
    if let Some(l) = d
        .layers
        .iter()
        .find(|l| ![OUTLINE, HOLES].contains(&l.name))
    {
        wrong.push(format!("có lớp {} lạ", quoted(l.name)));
    }
    match &d.outlines[..] {
        [o] => off_outline(o, plate, &mut wrong),
        all => wrong.push(format!("có {} vòng bao, cần đúng 1", all.len())),
    }
    let mut left: Vec<&Circle> = d.circles.iter().collect();
    if left.len() != holes.len() {
        wrong.push(format!("có {} vòng tròn, cần {}", left.len(), holes.len()));
    }
    for h in holes {
        let Some(k) = left.iter().position(|c| near(c.at, [h.x, h.y])) else {
            wrong.push(format!("không thấy lỗ {} tại {}", h.id, place([h.x, h.y])));
            continue;
        };
        let c = left.swap_remove(k);
        if (c.r - h.r()).abs() > LENGTH_TOLERANCE {
            wrong.push(format!(
                "lỗ {} vẽ bán kính {}, cần {}",
                h.id,
                num::dim(c.r),
                num::dim(h.r())
            ));
        }
        if c.layer != HOLES {
            wrong.push(format!(
                "lỗ {} nằm ở lớp {}, cần {HOLES}",
                h.id,
                quoted(c.layer)
            ));
        }
    }
    for c in left.iter().take(holes.len()) {
        wrong.push(format!(
            "thừa vòng tròn bán kính {} tại {}",
            num::dim(c.r),
            place(c.at)
        ));
    }
    if wrong.is_empty() { Ok(()) } else { Err(wrong) }
}
