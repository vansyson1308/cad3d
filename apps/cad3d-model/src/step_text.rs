//! What a STEP file is written with, beside the solids in it. The kernel takes the solids out of a file
//! and passes by what else is there, and another program may show just that.
//!
//! The file of one part is held to the lists below, see [`strange`]: the entities a part needs, and
//! the words the kernel writes. Every build so far has written these and no others. A kernel that
//! writes more stops every build until they are here too, and what is here has to stay, for the
//! packages already sent. A file of several parts in their places is held to the one written here for
//! the same parts, see [`unlike`].

use std::collections::{BTreeMap, BTreeSet};

use crate::names::one_line;

/// The entities there is one of: a second length unit or a second product would leave it open which
/// one is meant.
const ONE: [&str; 24] = [
    "ADVANCED_BREP_SHAPE_REPRESENTATION",
    "APPLICATION_CONTEXT",
    "APPLICATION_PROTOCOL_DEFINITION",
    "CLOSED_SHELL",
    "FILE_DESCRIPTION",
    "FILE_NAME",
    "FILE_SCHEMA",
    "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT",
    "GLOBAL_UNIT_ASSIGNED_CONTEXT",
    "LENGTH_MEASURE",
    "LENGTH_UNIT",
    "MANIFOLD_SOLID_BREP",
    "PARAMETRIC_REPRESENTATION_CONTEXT",
    "PLANE_ANGLE_UNIT",
    "PRODUCT",
    "PRODUCT_CONTEXT",
    "PRODUCT_DEFINITION",
    "PRODUCT_DEFINITION_CONTEXT",
    "PRODUCT_DEFINITION_FORMATION",
    "PRODUCT_DEFINITION_SHAPE",
    "PRODUCT_RELATED_PRODUCT_CATEGORY",
    "SHAPE_DEFINITION_REPRESENTATION",
    "SOLID_ANGLE_UNIT",
    "UNCERTAINTY_MEASURE_WITH_UNIT",
];

/// The entities there are several of. Most are the solid's own, and that is measured.
const SEVERAL: [&str; 24] = [
    "ADVANCED_FACE",
    "AXIS2_PLACEMENT_2D",
    "AXIS2_PLACEMENT_3D",
    "CARTESIAN_POINT",
    "CIRCLE",
    "CYLINDRICAL_SURFACE",
    "DEFINITIONAL_REPRESENTATION",
    "DIRECTION",
    "EDGE_CURVE",
    "EDGE_LOOP",
    "FACE_BOUND",
    "FACE_OUTER_BOUND",
    "GEOMETRIC_REPRESENTATION_CONTEXT",
    "LINE",
    "NAMED_UNIT",
    "ORIENTED_EDGE",
    "PCURVE",
    "PLANE",
    "REPRESENTATION_CONTEXT",
    "SEAM_CURVE",
    "SI_UNIT",
    "SURFACE_CURVE",
    "VECTOR",
    "VERTEX_POINT",
];

/// The words of every file, beside the name of the part and those of its faces.
const WORDS: [&str; 16] = [
    "",
    "2;1",
    "2D SPACE",
    "3D",
    "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }",
    "automotive_design",
    "core data for automotive mechanical design processes",
    "design",
    "distance_accuracy_value",
    "international standard",
    "mechanical",
    "part",
    "part definition",
    "springrep",
    "springrep solid",
    "the kernel linear tolerance",
];

/// The lines of a file that are not an entity or a line of the head: one head, one part with data, and
/// nothing after the end.
const PARTS: [&str; 7] = [
    "ISO-10303-21",
    "HEADER",
    "ENDSEC",
    "DATA",
    "ENDSEC",
    "END-ISO-10303-21",
    "",
];

/// The solid where it was made and nothing beside it: another program moves it with the first of
/// these, and shows a face or a curve that is listed too.
const PLACED: &str = "(AXIS2_PLACEMENT_3D('',CARTESIAN_POINT('',(0.0,0.0,0.0)),\
    DIRECTION('',(0.0,0.0,1.0)),DIRECTION('',(1.0,0.0,0.0))),MANIFOLD_SOLID_BREP),";
/// Its lengths in millimetres. Without a unit each program takes its own.
const MILLIMETRES: &str =
    "GLOBAL_UNIT_ASSIGNED_CONTEXT(((LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.)),";

/// The entities nothing refers to. All others of a file are there for one of these: what is not
/// belongs to no part, though a program that shows all it finds may show it.
const FIRST: [&str; 5] = [
    "APPLICATION_PROTOCOL_DEFINITION",
    "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION",
    "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION",
    "PRODUCT_RELATED_PRODUCT_CATEGORY",
    "SHAPE_DEFINITION_REPRESENTATION",
];

/// How far a number may lie from the same one worked out on another system, as a part of it, or as
/// it is where it is less than 1.
const SAME: f64 = 1e-9;

/// A file taken apart.
struct Apart<'a> {
    /// What stands between quotes, in order.
    words: Vec<&'a str>,
    /// How many of each entity there are.
    kinds: BTreeMap<&'a str, usize>,
    /// The file with its words put in letters, so that no word is taken for an entity.
    bare: String,
}

/// The entities of a file by their number, and what they are.
type Entities<'a> = BTreeMap<&'a str, &'a str>;

impl<'a> Apart<'a> {
    fn of(text: &'a str) -> Result<Apart<'a>, String> {
        let (mut words, mut kinds) = (Vec::new(), BTreeMap::new());
        let mut bare = String::new();
        // Every other piece is a word. A quote in a word is written twice, and leaves an empty piece
        // between the two halves.
        for (k, piece) in text.split('\'').enumerate() {
            if k % 2 == 1 {
                words.push(piece);
                bare.push('\'');
                bare.extend(
                    piece
                        .bytes()
                        .flat_map(|b| [b >> 4, b & 15].map(|h| char::from(b'a' + h))),
                );
                bare.push('\'');
                continue;
            }
            if piece.contains("/*") {
                // Where it ends, and with it what is a word after it, only the kernel's reader knows.
                return Err("có chú thích, tệp của chương trình này không có".into());
            }
            bare += piece;
            for (at, _) in piece.match_indices('(') {
                let of_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
                let name = piece[..at].trim_end().rsplit(|c| !of_name(c)).next();
                if let Some(name) = name.filter(|n| !n.is_empty()) {
                    *kinds.entry(name).or_default() += 1;
                }
            }
        }
        Ok(Apart { words, kinds, bare })
    }

    fn lines(&self) -> impl Iterator<Item = &str> {
        self.bare.split(';').map(str::trim)
    }

    /// Its entities, each given once and there for something, or what is wrong with them.
    fn entities(&self) -> Result<Entities<'_>, Vec<String>> {
        let mut wrong = Vec::new();
        if !self.lines().filter(|line| !line.contains('(')).eq(PARTS) {
            wrong.push("không gồm đúng một phần đầu và một phần dữ liệu".into());
        }
        let mut by_id = Entities::new();
        for line in self.lines() {
            let given = line.strip_prefix('#');
            if let Some((id, entity)) = given.and_then(|e| e.split_once('='))
                && by_id.insert(id, entity).is_some()
            {
                wrong.push(format!("#{id} được khai hai lần"));
            }
        }
        let mut named = by_id.values().flat_map(|e| refs(e));
        if let Some(id) = named.find(|id| !by_id.contains_key(id)) {
            wrong.push(format!("#{id} được nhắc tới mà không được khai"));
        }
        let mut left = by_id.clone();
        let mut next: Vec<&str> = FIRST
            .iter()
            .flat_map(|k| each(&by_id, k))
            .map(|e| e.0)
            .collect();
        while let Some(id) = next.pop() {
            next.extend(left.remove(id).into_iter().flat_map(refs));
        }
        if let Some((id, entity)) = left.first_key_value() {
            let kind = entity.trim_start_matches('(').split('(').next();
            let kind = short(kind.unwrap_or_default());
            let more = left.len();
            wrong.push(format!(
                "có {more} mục không thuộc chi tiết nào, một là #{id} {kind}"
            ));
        }
        if wrong.is_empty() {
            Ok(by_id)
        } else {
            Err(wrong)
        }
    }
}

/// The entities of `by_id` that are a `kind`.
fn each<'a>(by_id: &Entities<'a>, kind: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let is = move |e: &str| {
        e.strip_prefix(kind)
            .is_some_and(|rest| rest.starts_with('('))
    };
    by_id
        .iter()
        .filter(move |e| is(e.1))
        .map(|(id, e)| (*id, *e))
}

/// The numbers of the entities that `entity` refers to.
fn refs(entity: &str) -> impl Iterator<Item = &str> {
    entity.split('#').skip(1).map(|part| number(part).0)
}

/// Writes `entity` with each one it refers to in its place, but for the solids. `left` is how many
/// more may be written, for entities may refer to each other round and round.
fn spell(by_id: &Entities, entity: &str, left: &mut usize, out: &mut String) {
    if entity.starts_with("MANIFOLD_SOLID_BREP(") {
        *out += "MANIFOLD_SOLID_BREP";
        return;
    }
    let mut parts = entity.split('#');
    *out += parts.next().unwrap_or_default();
    for part in parts {
        let Some(less) = left.checked_sub(1) else {
            return;
        };
        *left = less;
        let (id, rest) = number(part);
        spell(by_id, by_id.get(id).unwrap_or(&""), left, out);
        *out += rest;
    }
}

/// The digits a text starts with, and what is after them.
fn number(text: &str) -> (&str, &str) {
    let end = text.find(|c: char| !c.is_ascii_digit());
    text.split_at(end.unwrap_or(text.len()))
}

/// What the file of one part has that such a file does not, or has not that it does. `names` are the
/// name of the part and those of its faces.
pub fn strange(text: &str, names: &[String]) -> Vec<String> {
    let file = match Apart::of(text) {
        Ok(file) => file,
        Err(why) => return vec![why],
    };
    let mut wrong = Vec::new();
    for word in &file.words {
        if !WORDS.contains(word) && !names.iter().any(|n| n == word) {
            wrong.push(format!("có chữ “{}” lạ", short(word)));
        }
    }
    for (name, n) in &file.kinds {
        if !ONE.contains(name) && !SEVERAL.contains(name) {
            wrong.push(format!("có {} lạ", short(name)));
        } else if ONE.contains(name) && *n > 1 {
            wrong.push(format!("có {n} {name}, cần 1"));
        }
    }
    let missing = ONE.iter().filter(|name| !file.kinds.contains_key(*name));
    wrong.extend(missing.map(|name| format!("thiếu {name}")));
    if !wrong.is_empty() {
        return wrong;
    }
    match file.entities() {
        Ok(by_id) => misplaced(&by_id),
        Err(wrong) => wrong,
    }
}

/// What is wrong with how the one solid of a file is listed.
fn misplaced(by_id: &Entities) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut shape = String::new();
    for (_, entity) in each(by_id, "ADVANCED_BREP_SHAPE_REPRESENTATION") {
        spell(by_id, entity, &mut 64, &mut shape);
    }
    if !shape.contains(PLACED) {
        wrong.push("khối bị đặt lệch gốc tọa độ, hoặc có thứ khác đi cùng khối".into());
    }
    if !shape.contains(MILLIMETRES) {
        wrong.push("khối không ghi đơn vị dài là mm".into());
    }
    wrong
}

/// What a file has other than `ours`, the one written here for the same parts in the same places:
/// its words, its entities, and all that is said of each part beside its solid: what it is called,
/// its colour, its unit, and where it goes. What the solids are, and which of them is which, is not
/// looked at: they are to be measured.
pub fn unlike(text: &str, ours: &str) -> Vec<String> {
    let (file, due) = match (Apart::of(text), Apart::of(ours)) {
        (Ok(file), Ok(due)) => (file, due),
        (Err(why), _) | (_, Err(why)) => return vec![why],
    };
    let mut wrong = Vec::new();
    let words: BTreeSet<&str> = due.words.iter().copied().collect();
    let odd: BTreeSet<&str> = file
        .words
        .iter()
        .copied()
        .filter(|w| !words.contains(w))
        .collect();
    wrong.extend(odd.iter().map(|w| format!("có chữ “{}” lạ", short(w))));
    // How many a solid is written with may hang on the last digit of a figure.
    let told = |name: &&&str| !SEVERAL.contains(*name);
    for name in file.kinds.keys().filter(told) {
        if !due.kinds.contains_key(name) {
            wrong.push(format!("có {} lạ", short(name)));
        }
    }
    for (name, want) in due.kinds.iter().filter(|k| told(&k.0)) {
        let n = file.kinds.get(name).copied().unwrap_or_default();
        if n != *want {
            wrong.push(format!("có {n} {name}, cần {want}"));
        }
    }
    let head = |f: &Apart| -> Vec<String> {
        let lines = f.lines().take_while(|line| *line != "DATA");
        lines.map(String::from).collect()
    };
    if wrong.is_empty() && head(&file) != head(&due) {
        wrong.push("phần đầu tệp ghi khác".into());
    }
    if !wrong.is_empty() {
        return wrong;
    }
    let (file, due) = match (file.entities(), due.entities()) {
        (Ok(file), Ok(due)) => (file, due),
        (Err(wrong), _) | (_, Err(wrong)) => return wrong,
    };
    for kind in FIRST {
        let all = |by_id: &Entities| -> Option<Vec<String>> {
            let one = |(_, entity)| {
                let (mut left, mut out) = (512, String::new());
                spell(by_id, entity, &mut left, &mut out);
                (left > 0).then_some(out)
            };
            each(by_id, kind).map(one).collect()
        };
        let (Some(mut said), Some(due)) = (all(&file), all(&due)) else {
            wrong.push(format!("{kind} dẫn tới quá nhiều mục khác"));
            continue;
        };
        for one in &due {
            match said.iter().position(|s| near(s, one)) {
                Some(k) => drop(said.swap_remove(k)),
                None => {
                    wrong.push(format!("{kind} ghi tên, màu, đơn vị hay chỗ đặt khác"));
                    break;
                }
            }
        }
    }
    wrong
}

/// Whether two entities say the same, their numbers but for the last digits.
fn near(a: &str, b: &str) -> bool {
    let parts = |s| str::split_inclusive(s, [',', '(', ')']);
    let same = |(a, b): (&str, &str)| {
        a == b || {
            let value = |s: &str| {
                s.trim_end_matches([',', '(', ')'])
                    .trim()
                    .parse::<f64>()
                    .ok()
            };
            a.chars().last() == b.chars().last()
                && value(a)
                    .zip(value(b))
                    .is_some_and(|(a, b)| (a - b).abs() <= SAME * b.abs().max(1.0))
        }
    };
    parts(a).count() == parts(b).count() && parts(a).zip(parts(b)).all(same)
}

/// As much of a text from a file as fits in a message.
fn short(text: &str) -> String {
    one_line(text).chars().take(80).collect()
}
