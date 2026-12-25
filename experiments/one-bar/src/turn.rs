//! Whether two solids keep a gap through a whole turn, not only at the angles tried.
//!
//! No point of a solid that turns moves farther than its distance from the axis times the angle.
//! So a gap g measured at one angle shows the two apart for g / R further, where R is the reach of
//! what turns, added up if both do; there the gap is measured again. The steps are as long as the
//! gap allows and leave no angle out. This is conservative advancement: B. Mirtich, "Impulse-based
//! Dynamic Simulation of Rigid Body Systems", PhD thesis, University of California, Berkeley, 1996.
//!
//! It holds for the nominal solids, turning about a fixed axis, as far as the kernel measures a gap
//! right.

use serde::Serialize;
use springrep::{
    ctx::{self, Ctx},
    math::Transform,
    overlap::{Body, Meeting},
};

/// How much less than the gap asked for is proven, mm. Every step is good for at least half of it:
/// steps as long as what is left over the gap asked for would never end where two parts come to
/// just that gap, and hardly where they close in slowly.
pub const SLACK: f64 = 1e-3;
/// How many angles are tried before giving up.
const MOST: usize = 20_000;
/// How many hairs past the last gap a contact is looked for.
const FEEL: usize = 4_000;
/// How many hairs on end two parts touch and share nothing before they are said to slide on each
/// other. Two that press into each other are through the kernel's tolerance in one or two.
const SLIDE: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "is")]
pub enum Through {
    /// The gap is at least `proven_mm` at every angle.
    #[serde(rename_all = "camelCase")]
    Free { proven_mm: f64 },
    /// They never meet, but come nearer than asked: first near this angle.
    #[serde(rename_all = "camelCase")]
    Close { from_degrees: f64 },
    /// They meet. Free up to the first angle; at the second they share material.
    #[serde(rename_all = "camelCase")]
    Meet {
        free_to_degrees: f64,
        met_at_degrees: f64,
    },
    /// They touch from this angle on, sharing nothing, as a face that slides on another does. Not
    /// followed further.
    #[serde(rename_all = "camelCase")]
    Slide { from_degrees: f64 },
    /// Not shown either way past this angle. Never taken for free.
    #[serde(rename_all = "camelCase")]
    Open { free_to_degrees: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Turned {
    pub through: Through,
    /// The least gap measured, and where.
    pub least_mm: f64,
    pub at_degrees: f64,
    /// At how many angles the two were measured.
    pub measured: usize,
}

/// Follows `a` and `b` from 0 to `to` degrees, `place` saying where each stands. Between two angles
/// no point of either comes nearer to the other than `reach` times the angle in radians. `asked` is
/// the gap they are to keep.
pub fn through(
    ctx: &Ctx,
    [a, b]: [&Body; 2],
    to: f64,
    reach: f64,
    asked: f64,
    place: impl Fn(f64) -> [Transform; 2],
) -> springrep::Result<Turned> {
    let gap = |t: f64| -> springrep::Result<Option<f64>> {
        let [pa, pb] = place(t);
        Ok(
            match ctx::overlap::meeting(ctx, a, b, &pb.then(&pa.inverse()))? {
                Meeting::Shared(_) => None,
                Meeting::Touching => Some(0.0),
                Meeting::Apart(g) => Some(g),
            },
        )
    };
    let per_degree = reach * std::f64::consts::PI / 180.0;
    let hair = SLACK / per_degree;
    let (mut t, mut measured, mut hairs) = (0.0f64, 0, 0);
    let mut touch: Option<(f64, usize)> = None;
    let mut least = (f64::INFINITY, 0.0);
    // Where they first came nearer than asked, and where first so near that a gap shows nothing.
    let (mut close, mut lost) = (None, None);
    let mut keep = (asked - SLACK / 2.0).max(SLACK);
    let through = loop {
        if measured == MOST || hairs > FEEL {
            break Through::Open {
                free_to_degrees: lost.unwrap_or(t),
            };
        }
        let is = gap(t)?;
        measured += 1;
        let Some(g) = is else {
            least = (0.0, t);
            break Through::Meet {
                free_to_degrees: lost.unwrap_or(0.0),
                met_at_degrees: t,
            };
        };
        if g < least.0 {
            least = (g, t);
        }
        touch = (g == 0.0).then(|| touch.map_or((t, 1), |(from, n)| (from, n + 1)));
        if let Some((from_degrees, SLIDE..)) = touch {
            break Through::Slide { from_degrees };
        }
        if g <= keep && close.is_none() && (t < to || g < keep) {
            // From here on, only whether they meet.
            close = Some(t);
            keep = SLACK;
        }
        if t >= to {
            break match (lost, close) {
                (Some(from), _) => Through::Open {
                    free_to_degrees: from,
                },
                (None, Some(from)) => Through::Close { from_degrees: from },
                (None, None) => Through::Free {
                    proven_mm: keep - SLACK / 2.0,
                },
            };
        }
        if g > keep {
            hairs = 0;
            t = (t + (g - keep + SLACK / 2.0) / per_degree).min(to);
        } else {
            // Feel for the contact, a hair at a time.
            lost.get_or_insert(t);
            hairs += 1;
            t = (t + hair).min(to);
        }
    };
    Ok(Turned {
        through,
        least_mm: least.0,
        at_degrees: least.1,
        measured,
    })
}
