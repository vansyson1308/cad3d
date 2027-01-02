//! What is wrong with a model, told so that a program can act on it: a code that stays the same, the
//! place in the model, what that place belongs to, the reason, and what to do about it.

use serde::Serialize;
use serde_json::{Value, json};

/// Every code there is, and when it is given. A program goes by these; the words beside them are for
/// people and may change.
pub const CODES: [(&str, &str); 85] = [
    (
        "schema_unsupported",
        "the model does not say it is hsa.parametric-model/v1",
    ),
    (
        "type_wrong",
        "a value is not of the kind of JSON that belongs there",
    ),
    ("field_missing", "a field that must be there is not"),
    ("field_unknown", "a field that means nothing there"),
    (
        "id_invalid",
        "an id is not a letter followed by letters, digits, _ or -, at most 40 in all",
    ),
    (
        "id_taken",
        "two parts, or two occurrences, differ only by the case of their letters",
    ),
    ("limit_exceeded", "more elements than a model may have"),
    ("not_finite", "a value is not a finite number"),
    (
        "out_of_range",
        "a value lies outside its own bounds or those of the kernel",
    ),
    (
        "unit_mismatch",
        "an expression has another unit than its place, or mixes units",
    ),
    (
        "expression_unknown",
        "an expression uses an operator there is not",
    ),
    (
        "expression_undefined",
        "an expression divides by zero or takes the root of less than zero",
    ),
    ("count_not_whole", "a count is not a whole number"),
    (
        "reference_missing",
        "an id is named that is not in the model",
    ),
    (
        "reference_cycle",
        "parameters or features refer to each other round and round",
    ),
    (
        "reference_is_group",
        "a pattern is named where one single body is needed",
    ),
    ("reference_repeated", "one feature is named twice in a list"),
    ("profile_open", "a path does not end where it started"),
    (
        "profile_invalid",
        "a loop crosses itself or another, encloses nothing or lies outside the first",
    ),
    (
        "plane_invalid",
        "a plane's normal and x are no directions, or not square to each other",
    ),
    ("axis_invalid", "an axis has no direction"),
    ("extent_invalid", "an extrusion or a turn has no extent"),
    (
        "copies_coincide",
        "two copies of a pattern stand at one angle",
    ),
    (
        "skip_invalid",
        "a pattern leaves out an instance it does not have, or all of them",
    ),
    (
        "edit_path_missing",
        "a change names a place the model does not have",
    ),
    (
        "edit_overlaps",
        "one change names a place inside that of another",
    ),
    ("feature_failed", "the kernel refused the feature"),
    (
        "feature_mismatch",
        "the kernel's solid is not the one the figures give",
    ),
    (
        "body_not_one_solid",
        "the body of a part is not one single solid",
    ),
    (
        "tool_misses",
        "a cut tool, or a part of one, takes nothing away",
    ),
    (
        "feature_unused",
        "a feature or profile the body of its part does not need",
    ),
    ("parameter_unused", "a parameter nothing refers to"),
    ("part_not_placed", "a part of which there is no occurrence"),
    ("interference", "two occurrences share material"),
    ("joint_unknown", "a joint is of no type there is"),
    ("ground_missing", "no part stands still"),
    (
        "driver_invalid",
        "the driven joint does not turn, or joins two parts that stand still",
    ),
    (
        "part_loose",
        "a part no joint ties to those that stand still",
    ),
    (
        "loop_unsupported",
        "joints close a loop that does not lie flat, which is not taken",
    ),
    (
        "placement_off",
        "a joint does not hold where the parts are placed",
    ),
    (
        "underconstrained",
        "with the driver given, parts are still free to move",
    ),
    (
        "joints_contradict",
        "more joints than it takes, and no pose that holds them all",
    ),
    (
        "joint_redundant",
        "joints say something twice, without contradicting each other",
    ),
    (
        "no_solution",
        "the mechanism does not reach some angles of its driver",
    ),
    (
        "singular",
        "the mechanism may go on in more than one way from an angle of its driver",
    ),
    ("travel_exceeded", "a joint goes past its min or max"),
    (
        "angle_out_of_range",
        "an angle was asked for that is not between the driver's ends",
    ),
    ("no_motion", "the model declares no joints"),
    (
        "range_invalid",
        "the stretch asked for does not lie within the driver's range",
    ),
    (
        "path_overlap",
        "two parts share room somewhere on the driver's way",
    ),
    (
        "path_unproven",
        "for a piece of the driver's way it is not shown that parts keep clear",
    ),
    (
        "path_touching",
        "two parts touch on the way where no contact is declared",
    ),
    (
        "path_unchecked",
        "the driver's whole way has not been scanned for this content",
    ),
    (
        "hole_count_wrong",
        "there are more or fewer openings than asked for, two tools at one place being one",
    ),
    (
        "hole_diameter_wrong",
        "a round hole is there and of another diameter than asked for",
    ),
    (
        "hole_misplaced",
        "a hole is there and its axis is not where or not the way it was asked for",
    ),
    (
        "hole_missing",
        "a cut leaves no hole: it takes nothing away, or a wider one took its wall",
    ),
    (
        "hole_not_through",
        "a hole that has to go through ends in material",
    ),
    (
        "hole_not_blind",
        "a hole that has to have a whole floor goes through, or its floor or wall is pierced",
    ),
    (
        "hole_blocked",
        "a round wall is whole and material stands inside it",
    ),
    (
        "holes_merged",
        "a hole runs into another cut, so that the two are one opening",
    ),
    (
        "hole_breaks_edge",
        "a hole runs out over an edge of its part, so that no wall goes round it",
    ),
    (
        "slot_wrong",
        "a slot where a round hole was asked for, the other way round, or a slot of another size",
    ),
    (
        "wall_too_thin",
        "less material than asked for between a hole and another surface, or between two faces",
    ),
    (
        "requirement_unproven",
        "whether the model is as asked for could not be found out",
    ),
    (
        "requirement_invalid",
        "what is asked for says nothing, or says two things that cannot both be",
    ),
    (
        "cam_wall_unread",
        "the plane of contact cuts no single wall from the solid of a cam",
    ),
    (
        "cam_wall_unsupported",
        "the wall of a cam is not of lines and arcs that close",
    ),
    (
        "placement_settled",
        "a roller or point is not placed on what it is pressed on: it is shown where the pressing brings it",
    ),
    (
        "turn_not_closed",
        "after a whole turn of an endless shaft a part is not back where it was",
    ),
    (
        "target_unsupported",
        "a target says another unit, way of turning or law than there is",
    ),
    (
        "target_angles",
        "the segments of a target do not go up in angle, or one is shorter than 0.01 degree",
    ),
    (
        "target_segment_wrong",
        "a segment of a target is not what its kind says, going by its two ends",
    ),
    (
        "target_open",
        "the segments of a target do not make one turn of 360 degrees that ends where it began",
    ),
    (
        "pressure_angle_exceeded",
        "a cam pushes its roller more aslant than it may",
    ),
    (
        "path_off_target",
        "the tool is farther from the target than it may be",
    ),
    (
        "cam_undercut",
        "the wall of a cam has a hollow the roller does not fit in",
    ),
    (
        "cam_edge",
        "the wall of a cam has a sharp edge the roller rides on",
    ),
    (
        "cam_out_of_reach",
        "a roller coming from outside is stopped by the wall before its place",
    ),
    (
        "cam_roller_unfit",
        "the solid of a roller is not round with the radius its joint says",
    ),
    (
        "rest_apart",
        "what is to rest on a flat face does not touch it",
    ),
    (
        "joint_apart",
        "two parts that a fixed joint holds together do not touch",
    ),
    (
        "cam_too_small",
        "the largest cam allowed has no room for the shaft",
    ),
    (
        "room_too_small",
        "the smallest mechanism there can be is larger than the room",
    ),
    (
        "search_exhausted",
        "the budget ran out before anything that fits was found: that proves nothing",
    ),
];

/// What a place in the model belongs to.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Object {
    /// `parameter`, `part`, `profile`, `feature`, `occurrence`, `joint`, `driver`, `probe`,
    /// `contact`, `motion`, `requirement` or `model`.
    pub kind: &'static str,
    pub id: String,
    /// The part a profile or feature is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

/// How much one matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// Nothing is saved or exported while it stands.
    Error,
    /// To be looked at, and no more.
    Caution,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub code: &'static str,
    pub severity: Severity,
    /// The place, its steps parted by dots: `parts.bracket.features.plate.to`.
    pub path: String,
    pub object: Object,
    pub reason: String,
    pub remedy: String,
    /// Figures that go with the code.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub details: Value,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} {}", self.path, self.reason, self.remedy)
    }
}

/// What the place `path` belongs to.
pub fn object(path: &str) -> Object {
    let steps: Vec<&str> = path.split('.').collect();
    let is = |kind, id: &str, part: Option<&str>| Object {
        kind,
        id: id.into(),
        part: part.map(String::from),
    };
    match steps.as_slice() {
        ["parameters", id, ..] => is("parameter", id, None),
        ["parts", part, "profiles", id, ..] => is("profile", id, Some(part)),
        ["parts", part, "features", id, ..] => is("feature", id, Some(part)),
        ["parts", id, ..] => is("part", id, None),
        ["occurrences", id, ..] => is("occurrence", id, None),
        ["motion", "joints", id, ..] => is("joint", id, None),
        ["motion", "driver", ..] => is("driver", "", None),
        ["motion", "probes", id, ..] => is("probe", id, None),
        ["motion", "contacts", id, ..] => is("contact", id, None),
        ["motion", ..] => is("motion", "", None),
        ["requirements", _, id, ..] => is("requirement", id, None),
        ["target", "segments", k, ..] => is("segment", k, None),
        ["target", ..] => is("target", "", None),
        _ => is("model", "", None),
    }
}

impl Problem {
    pub fn new(
        code: &'static str,
        path: impl Into<String>,
        reason: impl Into<String>,
        remedy: impl Into<String>,
    ) -> Problem {
        debug_assert!(CODES.iter().any(|c| c.0 == code), "{code} is not listed");
        let path = path.into();
        Problem {
            code,
            severity: Severity::Error,
            object: object(&path),
            path,
            reason: reason.into(),
            remedy: remedy.into(),
            details: Value::Null,
        }
    }

    pub fn caution(mut self) -> Problem {
        self.severity = Severity::Caution;
        self
    }

    pub fn with(mut self, details: Value) -> Problem {
        self.details = details;
        self
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

/// The codes of cams and of the way of a tool, which are the last of [`CODES`].
pub fn of_paths() -> &'static [(&'static str, &'static str)] {
    let first = CODES.iter().position(|c| c.0 == "cam_wall_unread");
    &CODES[first.unwrap_or(CODES.len())..]
}

/// The codes as they are given out.
pub fn codes() -> Value {
    Value::Object(
        CODES
            .iter()
            .map(|(code, when)| (code.to_string(), json!(when)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_belongs_to_the_nearest_thing_that_has_an_id() {
        let of = |p: &str| {
            let o = object(p);
            (o.kind, o.id, o.part)
        };
        assert_eq!(of("parameters.N.value"), ("parameter", "N".into(), None));
        assert_eq!(
            of("parts.a.features.f.to"),
            ("feature", "f".into(), Some("a".into()))
        );
        assert_eq!(
            of("parts.a.profiles.p"),
            ("profile", "p".into(), Some("a".into()))
        );
        assert_eq!(of("parts.a.body"), ("part", "a".into(), None));
        assert_eq!(
            of("occurrences.o.place.0"),
            ("occurrence", "o".into(), None)
        );
        assert_eq!(of("schema"), ("model", String::new(), None));
    }
}
