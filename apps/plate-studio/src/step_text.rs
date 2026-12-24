//! What the STEP file of a plate is written with. The kernel takes the solid out of a file and passes
//! by what else is there, and another program may show just that. So a file is held to the lists
//! below: the entities a plate needs, and the words the kernel writes. Every build so far has
//! written these and no others. A kernel that writes more stops every build until they are here too,
//! and what is here has to stay, for the packages already sent.

use std::collections::BTreeMap;

use crate::project::one_line;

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

/// Writes `entity` with each one it refers to in its place, but for the solid. `left` is how many more
/// may be written, for entities may refer to each other round and round.
fn spell(by_id: &BTreeMap<&str, &str>, entity: &str, left: &mut usize, out: &mut String) {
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

/// What a file has that the file of a plate does not, or has not that it does. `names` are the name
/// of the part and those of its faces.
pub fn strange(text: &str, names: &[String]) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut entities: BTreeMap<&str, usize> = BTreeMap::new();
    // The file with its words left out, so that no word is taken for an entity.
    let mut bare = String::new();
    // Every other piece is a word. A quote in a word is written twice, and leaves an empty piece
    // between the two halves.
    for (k, piece) in text.split('\'').enumerate() {
        if k % 2 == 1 {
            if !WORDS.contains(&piece) && !names.iter().any(|n| n == piece) {
                wrong.push(format!("có chữ “{}” lạ", short(piece)));
            }
            bare += "''";
            continue;
        }
        if piece.contains("/*") {
            // Where it ends, and with it what is a word after it, only the kernel's reader knows.
            return vec!["có chú thích, tệp của tấm không có".into()];
        }
        bare += piece;
        for (at, _) in piece.match_indices('(') {
            let of_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let name = piece[..at].trim_end().rsplit(|c| !of_name(c)).next();
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                *entities.entry(name).or_default() += 1;
            }
        }
    }
    for (name, n) in &entities {
        if !ONE.contains(name) && !SEVERAL.contains(name) {
            wrong.push(format!("có {} lạ", short(name)));
        } else if ONE.contains(name) && *n > 1 {
            wrong.push(format!("có {n} {name}, cần 1"));
        }
    }
    let missing = ONE.iter().filter(|name| !entities.contains_key(*name));
    wrong.extend(missing.map(|name| format!("thiếu {name}")));
    let lines = bare.split(';').map(str::trim);
    if !lines.filter(|line| !line.contains('(')).eq(PARTS) {
        wrong.push("không gồm đúng một phần đầu và một phần dữ liệu".into());
    }
    if wrong.is_empty() {
        wrong = misplaced(&bare);
    }
    wrong
}

/// What is wrong with how the entities of a file, its words left out, refer to each other.
fn misplaced(text: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut by_id: BTreeMap<&str, &str> = BTreeMap::new();
    for line in text.split(';') {
        let given = line.trim().strip_prefix('#');
        if let Some((id, entity)) = given.and_then(|e| e.split_once('='))
            && by_id.insert(id, entity).is_some()
        {
            wrong.push(format!("#{id} được khai hai lần"));
        }
    }
    let mut named = by_id.values().flat_map(|e| e.split('#').skip(1));
    if let Some(e) = named.find(|e| !by_id.contains_key(number(e).0)) {
        wrong.push(format!("#{} được nhắc tới mà không được khai", number(e).0));
    }
    let mut shape = String::new();
    for entity in by_id.values() {
        if entity.starts_with("ADVANCED_BREP_SHAPE_REPRESENTATION(") {
            spell(&by_id, entity, &mut 64, &mut shape);
        }
    }
    if !shape.contains(PLACED) {
        wrong.push("khối bị đặt lệch gốc tọa độ, hoặc có thứ khác đi cùng khối".into());
    }
    if !shape.contains(MILLIMETRES) {
        wrong.push("khối không ghi đơn vị dài là mm".into());
    }
    wrong
}

/// As much of a text from a file as fits in a message.
fn short(text: &str) -> String {
    one_line(text).chars().take(80).collect()
}
