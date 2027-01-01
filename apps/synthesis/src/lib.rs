//! From the way a tool is to go, `hsa.path-target/v1`, to a mechanism that takes it there: three disc
//! cams on one shaft and what is between them and the tool. What comes out is an ordinary declared
//! model, solids and joints, with the target beside it.
//!
//! This is the one place that reads a target to make something of it. It says nothing of how the
//! mechanism goes: that is worked out from its solids and joints by [`parametric::moving`], which
//! never sees the target, and only then held against it. A mistake in here shows there.
//!
//! A new mechanism takes the place of a whole model. What was added to the old one by hand, or
//! changed in it, is told first: [`by_hand`].

mod hand;
mod law;
mod layout;
mod limits;
mod profile;
mod search;

/// How wide the flat round end of the tool is, mm. Its middle is what goes along the target.
pub const TOOL_END: f64 = layout::ROD;

pub use hand::{Forgotten, Kept, Lost, Outgrown, by_hand};
pub use limits::{BUDGET, Limits, Said, known};
pub use search::{Made, Refused, Search, synthesize};
