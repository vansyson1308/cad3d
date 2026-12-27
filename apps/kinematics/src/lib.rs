//! Where the bodies of a mechanism stand for each angle of its one driver. The mechanism is given
//! as bodies and the joints between them and nothing else: no table of positions, no formula of any
//! one mechanism, and nothing of how it is drawn.

pub mod cam;
mod course;
pub mod enclose;
pub mod held;
pub mod linear;
pub mod mechanism;
mod near;
pub mod num;
pub mod push;
pub mod scan;
mod shared;
mod skin;
pub mod solve;
pub mod wall;
