//! Where each figure of a plate came from. A program that fills in what nobody gave must be able to
//! say so later, to another client and after a restart, or its own number passes for the user's.
//!
//! Origins are kept beside the figures and are no part of their code: the same plate has the same
//! code whoever gave its numbers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::edit::Set;
use crate::model::PlateSpec;

/// The figures of a plate that a drawing gives, by their paths.
pub const FIGURES: [&str; 13] = [
    "plate.width",
    "plate.height",
    "plate.thickness",
    "a.pitchX",
    "a.pitchY",
    "a.diameter",
    "a.centerX",
    "a.centerY",
    "b.pitchX",
    "b.pitchY",
    "b.diameter",
    "b.centerX",
    "b.centerY",
];

/// The values of [`FIGURES`] in `s`.
pub fn values(s: &PlateSpec) -> [f64; 13] {
    let (p, a, b) = (&s.plate, &s.a, &s.b);
    [
        p.width,
        p.height,
        p.thickness,
        a.pitch_x,
        a.pitch_y,
        a.diameter,
        a.center_x,
        a.center_y,
        b.pitch_x,
        b.pitch_y,
        b.diameter,
        b.center_x,
        b.center_y,
    ]
}

/// The figures of `s` by their paths.
pub fn figures(s: &PlateSpec) -> BTreeMap<&'static str, f64> {
    FIGURES.into_iter().zip(values(s)).collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Given in the call that made the project. That it was read rightly is not said.
    Provided,
    /// Left out of that call: the program's own starting value.
    Defaulted,
    /// Changed or given again since, by anyone.
    Edited,
    /// Stored before origins were, or brought in from a file.
    #[default]
    Unknown,
}

impl Origin {
    /// Whether nobody is known to have given the figure.
    pub fn unsaid(self) -> bool {
        matches!(self, Origin::Defaulted | Origin::Unknown)
    }
}

/// The origin of each of [`FIGURES`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    into = "BTreeMap<String, Origin>",
    try_from = "BTreeMap<String, Origin>"
)]
pub struct Origins([Origin; 13]);

impl From<Origins> for BTreeMap<String, Origin> {
    fn from(o: Origins) -> Self {
        FIGURES.map(String::from).into_iter().zip(o.0).collect()
    }
}

impl TryFrom<BTreeMap<String, Origin>> for Origins {
    type Error = String;

    fn try_from(mut from: BTreeMap<String, Origin>) -> Result<Origins, String> {
        let mut out = Origins::default();
        for (one, path) in out.0.iter_mut().zip(FIGURES) {
            *one = from
                .remove(path)
                .ok_or_else(|| format!("thiếu nguồn của {path}"))?;
        }
        match from.pop_first() {
            Some((path, _)) => Err(format!("không có số liệu tên {path}")),
            None => Ok(out),
        }
    }
}

impl Origins {
    /// Of a project the program made up whole.
    pub const DEFAULTED: Origins = Origins([Origin::Defaulted; 13]);

    /// Of a project made with the figures of `set`.
    pub fn started(set: &Set) -> Origins {
        Origins(FIGURES.map(|path| match set.contains_key(path) {
            true => Origin::Provided,
            false => Origin::Defaulted,
        }))
    }

    /// After a change from `was` to `is` that names the figures `given`, whether or not they had
    /// that value before.
    pub fn after(self, was: &PlateSpec, is: &PlateSpec, given: &[String]) -> Origins {
        let (was, is) = (values(was), values(is));
        let mut out = self;
        for (k, path) in FIGURES.iter().enumerate() {
            if was[k] != is[k] || given.iter().any(|g| g == path) {
                out.0[k] = Origin::Edited;
            }
        }
        out
    }

    /// Which of them are not as in `other`.
    pub fn unlike(self, other: Origins) -> [bool; 13] {
        std::array::from_fn(|k| self.0[k] != other.0[k])
    }

    /// The same, with `which` of the figures edited.
    pub fn edited(mut self, which: [bool; 13]) -> Origins {
        for (one, _) in self.0.iter_mut().zip(which).filter(|(_, yes)| *yes) {
            *one = Origin::Edited;
        }
        self
    }

    /// The figures nobody is known to have given, with their values in `s`.
    pub fn unsaid(self, s: &PlateSpec) -> impl Iterator<Item = (&'static str, f64)> {
        let all = FIGURES.into_iter().zip(values(s)).zip(self.0);
        all.filter(|(_, o)| o.unsaid()).map(|(figure, _)| figure)
    }
}

/// The origins as one word of thirteen letters, for the hundreds of steps a project remembers.
pub mod letters {
    use super::{Origin, Origins};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    const LETTERS: [(char, Origin); 4] = [
        ('p', Origin::Provided),
        ('d', Origin::Defaulted),
        ('e', Origin::Edited),
        ('u', Origin::Unknown),
    ];

    pub fn serialize<S: Serializer>(o: &Origins, s: S) -> Result<S::Ok, S::Error> {
        let letter = |o: &Origin| LETTERS.iter().find(|l| l.1 == *o).map(|l| l.0);
        s.serialize_str(&o.0.iter().filter_map(letter).collect::<String>())
    }

    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Origins, D::Error> {
        let text = String::deserialize(d)?;
        let read = |c| LETTERS.iter().find(|l| l.0 == c).map(|l| l.1);
        let all: Option<Vec<Origin>> = text.chars().map(read).collect();
        let all = all.and_then(|v| v.try_into().ok());
        all.map(Origins)
            .ok_or_else(|| D::Error::custom(format!("“{text}” không phải nguồn của 13 số")))
    }
}
